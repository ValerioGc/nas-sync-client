mod check;
mod client;
mod commands;
mod discovery;
#[cfg(target_os = "linux")]
mod emblem;
mod engine;
mod error;
#[cfg(target_os = "linux")]
mod gnome;
mod history;
mod i18n;
mod known;
mod log;
mod nas;
mod notices;
mod opener;
#[cfg(target_os = "linux")]
mod panel;
mod secret;
mod settings;
mod storage;
mod system_command;
mod titlebar;
mod tls;
mod tray;

#[cfg(test)]
#[path = "../tests/support/mod.rs"]
mod test_support;

use client::{Client, UNREACHABLE_NOTICE};
use commands::AppState;
use std::{sync::Arc, time::Duration};
use tauri::{App, AppHandle, Emitter, Manager, RunEvent};
use tauri_plugin_autostart::MacosLauncher;
use tauri_plugin_notification::NotificationExt as _;

const TICK: Duration = Duration::from_secs(5);
const TICK_HIDDEN: Duration = Duration::from_secs(20);
/// Time for a shell that already knows the extension to connect to the client.
#[cfg(target_os = "linux")]
const PANEL_ANSWER: Duration = Duration::from_secs(5);
const STATE_EVENT: &str = "client-state";

fn notify(app: &AppHandle, notice: notices::Notice) {
    let _ = app
        .notification()
        .builder()
        .title(notice.title)
        .body(notice.body)
        .show();
}

/// Reads the state, updates the tray and notifies when the NAS stays unreachable.
async fn watch(app: AppHandle, client: Arc<Client>) {
    let mut told_unreachable = false;
    #[cfg(target_os = "linux")]
    let mut marked = None;
    loop {
        client.tick().await;
        let snapshot = client.snapshot().await;
        let settings = client.settings().await;
        if let Some(tray) = app.try_state::<tray::Tray<tauri::Wry>>() {
            tray.update(&snapshot, &settings.appearance.locale);
        }
        #[cfg(target_os = "linux")]
        {
            commands::publish(&app, &client).await;
            mark_folders(&app, &client, &mut marked).await;
        }
        let _ = app.emit(STATE_EVENT, ());
        let unreachable = client
            .unreachable_for()
            .await
            .is_some_and(|elapsed| elapsed >= UNREACHABLE_NOTICE);
        if unreachable && !told_unreachable && settings.notifications {
            notify(&app, notices::unreachable(&settings.appearance.locale));
        }
        told_unreachable = unreachable;
        let shown = [tray::MAIN, tray::MINI].into_iter().any(|label| {
            app.get_webview_window(label)
                .and_then(|window| window.is_visible().ok())
                .unwrap_or(false)
        });
        tokio::select! {
            () = tokio::time::sleep(if shown { TICK } else { TICK_HIDDEN }) => {},
            () = client.changed.notified() => {},
        }
    }
}

/// Keeps the badge on the folders in sync, when they are not those of the last time.
#[cfg(target_os = "linux")]
async fn mark_folders(
    app: &AppHandle,
    client: &Client,
    marked: &mut Option<Vec<std::path::PathBuf>>,
) {
    let Some(folders) = client.synced_folders().await else {
        return;
    };
    if marked.as_ref() == Some(&folders) {
        return;
    }
    let (Ok(config), Ok(data)) = (app.path().app_config_dir(), app.path().app_data_dir()) else {
        return;
    };
    let wanted = folders.clone();
    let done = tauri::async_runtime::spawn_blocking(move || {
        emblem::Emblems::new(&config, &data).mark(&wanted);
    })
    .await;
    if done.is_ok() {
        *marked = Some(folders);
    }
}

/// Follows the events of the engine into the history.
async fn follow(app: AppHandle, client: Arc<Client>) {
    let mut since = 0;
    loop {
        match client.follow_events(since).await {
            Ok((last, entries)) => {
                since = last;
                let entries = client.record(entries);
                #[cfg(target_os = "linux")]
                if !entries.is_empty() {
                    commands::publish(&app, &client).await;
                }
                let settings = client.settings().await;
                if settings.notifications {
                    if let Some(notice) = notices::of_entries(&entries, &settings.appearance.locale)
                    {
                        notify(&app, notice);
                    }
                }
            }
            Err(_) => {
                since = 0;
                tokio::time::sleep(TICK).await;
            }
        }
    }
}

/// Gives the engine its configuration at every start.
async fn configure(client: Arc<Client>) {
    let Some(engine) = client.engine.clone() else {
        return;
    };
    loop {
        engine.started.notified().await;
        client.engine_started().await;
        client.changed.notify_one();
    }
}

/// Installs the GNOME extension at the first start, and brings it to this version at the others.
#[cfg(target_os = "linux")]
async fn prepare_panel(app: AppHandle, client: Arc<Client>) {
    let settings = client.settings().await;
    match settings.panel {
        Some(true) => {
            let started = app.state::<panel::Panel>().start();
            let data = app.path().data_dir().ok();
            let installed = tauri::async_runtime::spawn_blocking(move || {
                data.is_some_and(|data| gnome::Extension::new(&data).install().is_ok())
            })
            .await;
            if started.is_err() || !matches!(installed, Ok(true)) {
                client.log.write("GNOME extension not prepared");
            }
        }
        Some(false) => {}
        None => {
            if !commands::adopt_panel(&app).await {
                return;
            }
            tokio::time::sleep(PANEL_ANSWER).await;
            if settings.notifications && !app.state::<panel::Panel>().connected() {
                notify(&app, notices::panel_at_login(&settings.appearance.locale));
            }
        }
    }
}

/// Prepares the GNOME extension and follows its commands.
#[cfg(target_os = "linux")]
fn start_panel(app: &App, client: &Arc<Client>) {
    let (sender, mut commands) = tokio::sync::mpsc::unbounded_channel();
    let runtime = app.path().runtime_dir().ok();
    app.manage(panel::Panel::new(runtime, sender));
    let (handle, client) = (app.handle().clone(), client.clone());
    tauri::async_runtime::spawn(prepare_panel(handle.clone(), client.clone()));
    tauri::async_runtime::spawn(async move {
        while let Some(command) = commands.recv().await {
            match command {
                panel::Command::Open => tray::show_main(&handle),
                panel::Command::Pause => drop(client.set_paused(true).await),
                panel::Command::Resume => drop(client.set_paused(false).await),
                panel::Command::Quit => handle.exit(0),
            }
        }
    });
}

fn setup(app: &mut App) -> Result<(), Box<dyn std::error::Error>> {
    let config = app.path().app_config_dir()?;
    let data = app.path().app_data_dir()?;
    let engine = engine::Engine::new(engine::program(), data.join("engine"));
    let client = Arc::new(Client::new(
        config,
        Arc::new(secret::Keyring),
        engine.clone(),
    ));
    app.manage(AppState::new(client.clone()));
    titlebar::create_windows(app)?;
    let tray = tray::create(app.handle(), |app| {
        let Some(state) = app.try_state::<AppState>() else {
            return;
        };
        let client = state.client.clone();
        tauri::async_runtime::spawn(async move {
            let paused = client.settings().await.paused;
            let _ = client.set_paused(!paused).await;
        });
    })?;
    app.manage(tray);

    #[cfg(target_os = "linux")]
    start_panel(app, &client);

    let handle = app.handle().clone();
    tauri::async_runtime::spawn({
        let client = client.clone();
        async move {
            commands::apply_autostart(&handle, client.settings().await.autostart);
        }
    });
    if let Some(engine) = engine {
        tauri::async_runtime::spawn(engine.supervise());
    }
    tauri::async_runtime::spawn(configure(client.clone()));
    tauri::async_runtime::spawn(watch(app.handle().clone(), client.clone()));
    tauri::async_runtime::spawn(follow(app.handle().clone(), client.clone()));

    let minimized = std::env::args().any(|argument| argument == tray::MINIMIZED)
        && tauri::async_runtime::block_on(client.settings()).start_minimized;
    if !minimized {
        tray::show_main(app.handle());
    }
    Ok(())
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            tray::show_main(app);
        }))
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec![tray::MINIMIZED]),
        ))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .setup(setup)
        .on_window_event(tray::window_event)
        .invoke_handler(tauri::generate_handler![
            commands::get_state,
            commands::get_history,
            commands::default_name,
            commands::discover_nas,
            commands::probe_nas,
            commands::connect_nas,
            commands::move_nas,
            commands::check_connection,
            commands::disconnect_nas,
            commands::nas_folders,
            commands::pick_folder,
            commands::create_sync,
            commands::update_sync,
            commands::remove_sync,
            commands::open_sync_folder,
            commands::set_paused,
            commands::save_preferences,
            commands::panel_state,
            commands::update_state,
            commands::set_appearance,
            commands::open_main,
            commands::hide_mini,
            commands::quit_app,
            titlebar::minimize_window,
            titlebar::toggle_maximize_window,
            titlebar::close_window,
            titlebar::start_window_dragging,
            titlebar::window_rounded,
        ])
        .build(tauri::generate_context!())
        .expect("error while building NAS Sync")
        .run(|app, event| {
            if let RunEvent::Exit = event {
                #[cfg(target_os = "linux")]
                if let Some(panel) = app.try_state::<panel::Panel>() {
                    panel.stop();
                }
                if let Some(engine) = app
                    .try_state::<AppState>()
                    .and_then(|state| state.client.engine.clone())
                {
                    engine.stop();
                }
            }
        });
}
