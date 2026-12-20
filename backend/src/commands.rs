//! Commands invoked by the windows. Each command validates its input and fails with an error code.
//! Network and engine work runs outside the window thread.

use crate::{
    check::Report,
    client::{computer_name, Client, Snapshot},
    discovery::{self, NasDevice},
    error::ClientError,
    history::Entry,
    nas::{Choice, NewSync, Probe, SyncChange},
    opener,
    settings::{Appearance, Preferences},
    tray,
};
#[cfg(target_os = "linux")]
use crate::{
    gnome::{self, Extension},
    panel::{self, Panel, PanelState},
};
use serde::Serialize;
use std::sync::Arc;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_autostart::ManagerExt as _;
use tauri_plugin_dialog::DialogExt as _;

pub struct AppState {
    pub client: Arc<Client>,
    /// Serializes state changes requested by multiple windows.
    operation: tokio::sync::Mutex<()>,
}

impl AppState {
    pub fn new(client: Arc<Client>) -> Self {
        Self {
            client,
            operation: tokio::sync::Mutex::new(()),
        }
    }
}

type Answer<T> = Result<T, ClientError>;

async fn exclusive<T>(
    state: &AppState,
    name: &str,
    work: impl std::future::Future<Output = Answer<T>>,
) -> Answer<T> {
    let _guard = state.operation.try_lock().map_err(|_| ClientError::Busy)?;
    let answer = work.await;
    if let Err(error) = &answer {
        state.client.log.write(&format!("{name} failed: {error:?}"));
    }
    answer
}

#[tauri::command]
pub async fn get_state(state: State<'_, AppState>) -> Answer<Snapshot> {
    Ok(state.client.snapshot().await)
}

#[tauri::command]
pub fn get_history(state: State<'_, AppState>, limit: usize) -> Vec<Entry> {
    state.client.history(limit)
}

#[tauri::command]
pub fn default_name() -> String {
    computer_name()
}

#[tauri::command]
pub async fn discover_nas(target: Option<String>) -> Answer<Vec<NasDevice>> {
    let target = discovery::parse_target(target.as_deref().unwrap_or_default())?;
    tauri::async_runtime::spawn_blocking(move || discovery::discover(target))
        .await
        .map_err(|_| ClientError::NetworkUnavailable)?
}

#[tauri::command]
pub async fn probe_nas(state: State<'_, AppState>, host: String, port: u16) -> Answer<Probe> {
    state.client.probe(&host, port).await
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn connect_nas(
    state: State<'_, AppState>,
    host: String,
    port: u16,
    fingerprint: String,
    username: String,
    password: String,
    name: String,
) -> Answer<()> {
    exclusive(
        &state,
        "connect_nas",
        state
            .client
            .connect(&host, port, &fingerprint, &username, &password, &name),
    )
    .await
}

#[tauri::command]
pub async fn move_nas(state: State<'_, AppState>, host: String, port: u16) -> Answer<()> {
    exclusive(&state, "move_nas", state.client.move_link(&host, port)).await
}

/// Checks each step of the saved link, from the address to the exchange of files.
#[tauri::command]
pub async fn check_connection(state: State<'_, AppState>) -> Answer<Report> {
    state.client.check().await
}

#[tauri::command]
pub async fn disconnect_nas(state: State<'_, AppState>) -> Answer<()> {
    exclusive(&state, "disconnect_nas", state.client.disconnect()).await
}

#[tauri::command]
pub async fn nas_folders(state: State<'_, AppState>, path: String) -> Answer<Vec<Choice>> {
    state.client.folders(&path).await
}

/// Opens the folder dialog of the system and returns the chosen path, or nothing when cancelled.
#[tauri::command]
pub async fn pick_folder(app: AppHandle) -> Answer<Option<String>> {
    tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .file()
            .blocking_pick_folder()
            .and_then(|folder| folder.into_path().ok())
            .map(|path| path.to_string_lossy().into_owned())
    })
    .await
    .map_err(|_| ClientError::Busy)
}

#[tauri::command]
pub async fn create_sync(state: State<'_, AppState>, sync: NewSync) -> Answer<()> {
    exclusive(&state, "create_sync", state.client.create(sync)).await
}

#[tauri::command]
pub async fn update_sync(state: State<'_, AppState>, id: String, change: SyncChange) -> Answer<()> {
    exclusive(&state, "update_sync", state.client.change(&id, change)).await
}

#[tauri::command]
pub async fn remove_sync(state: State<'_, AppState>, id: String) -> Answer<()> {
    exclusive(&state, "remove_sync", state.client.remove(&id)).await
}

/// Opens the folder of a sync on this computer. The window names the sync, never the path.
#[tauri::command]
pub async fn open_sync_folder(state: State<'_, AppState>, id: String) -> Answer<()> {
    let folder = state.client.local_folder(&id).await?;
    tauri::async_runtime::spawn_blocking(move || opener::open(&folder))
        .await
        .map_err(|_| ClientError::FolderNotOpened)?
}

#[tauri::command]
pub async fn set_paused(state: State<'_, AppState>, paused: bool) -> Answer<()> {
    exclusive(&state, "set_paused", state.client.set_paused(paused)).await
}

#[tauri::command]
pub async fn save_preferences(
    app: AppHandle,
    state: State<'_, AppState>,
    preferences: Preferences,
) -> Answer<()> {
    exclusive(&state, "save_preferences", async {
        #[cfg(target_os = "linux")]
        if state.client.settings().await.preferences().panel != preferences.panel {
            change_panel(&app, &state.client, preferences.panel).await?;
        }
        state.client.save_preferences(preferences).await
    })
    .await?;
    apply_autostart(&app, preferences.autostart);
    Ok(())
}

/// Installs or removes the GNOME extension, and starts or stops answering it.
#[cfg(target_os = "linux")]
async fn change_panel(app: &AppHandle, client: &Client, enabled: bool) -> Answer<()> {
    let data = app
        .path()
        .data_dir()
        .map_err(|_| ClientError::ExtensionNotChanged)?;
    let panel = app.state::<Panel>();
    if enabled {
        publish(app, client).await;
        panel
            .start()
            .map_err(|_| ClientError::ExtensionNotChanged)?;
    } else {
        panel.stop();
    }
    let changed = tauri::async_runtime::spawn_blocking(move || {
        let extension = Extension::new(&data);
        if enabled {
            extension.enable()
        } else {
            extension.disable()
        }
    })
    .await
    .map_err(|_| ClientError::ExtensionNotChanged)?;
    if enabled && changed.is_err() {
        panel.stop();
    }
    changed
}

/// Installs the GNOME extension at the first start of the client, unless the choice was already made.
/// After a failure the next start tries again. Returns whether the extension was installed now.
#[cfg(target_os = "linux")]
pub async fn adopt_panel(app: &AppHandle) -> bool {
    let state = app.state::<AppState>();
    let _guard = state.operation.lock().await;
    let client = &state.client;
    if client.settings().await.panel.is_some()
        || !tauri::async_runtime::spawn_blocking(gnome::installed_by_default)
            .await
            .unwrap_or(false)
    {
        return false;
    }
    let adopted = match change_panel(app, client, true).await {
        Ok(()) => {
            let preferences = Preferences {
                panel: true,
                ..client.settings().await.preferences()
            };
            client.save_preferences(preferences).await
        }
        Err(error) => Err(error),
    };
    if let Err(error) = &adopted {
        client
            .log
            .write(&format!("GNOME extension not installed: {error:?}"));
    }
    adopted.is_ok()
}

/// Gives the GNOME extension the state and the latest files.
#[cfg(target_os = "linux")]
pub async fn publish(app: &AppHandle, client: &Client) {
    let snapshot = client.snapshot().await;
    let entries = client.history(panel::ENTRIES);
    app.state::<Panel>()
        .publish(panel::view(&snapshot, &entries));
}

/// The state of the GNOME extension, or nothing on other systems.
#[cfg(target_os = "linux")]
#[tauri::command]
pub async fn panel_state(panel: State<'_, Panel>) -> Answer<Option<PanelState>> {
    if panel.connected() {
        return Ok(Some(PanelState::Active));
    }
    let supported = tauri::async_runtime::spawn_blocking(gnome::supported)
        .await
        .unwrap_or(false);
    Ok(Some(if supported {
        PanelState::Inactive
    } else {
        PanelState::Unsupported
    }))
}

#[cfg(not(target_os = "linux"))]
#[tauri::command]
pub fn panel_state() -> Option<()> {
    None
}

#[derive(Debug, Serialize)]
pub struct UpdateState {
    status: &'static str,
    version: &'static str,
}

/// The installed version. No update source is configured, so the status is always `unavailable`.
#[tauri::command]
pub fn update_state() -> UpdateState {
    UpdateState {
        status: "unavailable",
        version: env!("CARGO_PKG_VERSION"),
    }
}

/// Enables or disables the start of the client with the system, as the preferences require.
pub fn apply_autostart(app: &AppHandle, enabled: bool) {
    let launcher = app.autolaunch();
    if launcher.is_enabled().unwrap_or(false) != enabled {
        let _ = if enabled {
            launcher.enable()
        } else {
            launcher.disable()
        };
    }
}

#[tauri::command]
pub async fn set_appearance(state: State<'_, AppState>, appearance: Appearance) -> Answer<()> {
    state.client.set_appearance(appearance).await
}

#[tauri::command]
pub fn open_main(app: AppHandle) {
    tray::show_main(&app);
}

#[tauri::command]
pub fn hide_mini(app: AppHandle) {
    if let Some(window) = app.get_webview_window(tray::MINI) {
        let _ = window.hide();
    }
}

#[tauri::command]
pub fn quit_app(app: AppHandle) {
    app.exit(0);
}
