//! The windows of the client and the commands of their own title bar.

use serde::Serialize;
use tauri::{App, WebviewWindow, WebviewWindowBuilder};

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowError {
    Unavailable,
}

/// Creates the windows of the configuration. On Linux they are transparent, since the interface
/// draws their rounded corners. Windows rounds the corners by itself.
pub fn create_windows(app: &App) -> tauri::Result<()> {
    for config in &app.config().app.windows {
        let builder = WebviewWindowBuilder::from_config(app, config)?;
        #[cfg(target_os = "linux")]
        let builder = builder.transparent(true);
        builder.build()?;
    }
    Ok(())
}

/// Whether the interface rounds the corners, which a window that fills the screen never has.
#[tauri::command]
pub fn window_rounded(window: WebviewWindow) -> bool {
    let fills_screen = || {
        let monitor = window.current_monitor().ok().flatten();
        monitor.is_some_and(|monitor| {
            window
                .inner_size()
                .is_ok_and(|size| size == *monitor.size())
        })
    };
    cfg!(target_os = "linux") && !window.is_maximized().unwrap_or(false) && !fills_screen()
}

#[tauri::command]
pub fn minimize_window(window: WebviewWindow) -> Result<(), WindowError> {
    window.minimize().map_err(|_| WindowError::Unavailable)
}

#[tauri::command]
pub fn toggle_maximize_window(window: WebviewWindow) -> Result<bool, WindowError> {
    let is_maximized = window
        .is_maximized()
        .map_err(|_| WindowError::Unavailable)?;
    let result = if is_maximized {
        window.unmaximize()
    } else {
        window.maximize()
    };
    result.map_err(|_| WindowError::Unavailable)?;

    Ok(!is_maximized)
}

/// Hides the main window while sync continues through the tray.
#[tauri::command]
pub fn close_window(window: WebviewWindow) -> Result<(), WindowError> {
    window.hide().map_err(|_| WindowError::Unavailable)
}

#[tauri::command]
pub fn start_window_dragging(window: WebviewWindow) -> Result<(), WindowError> {
    window
        .start_dragging()
        .map_err(|_| WindowError::Unavailable)
}
