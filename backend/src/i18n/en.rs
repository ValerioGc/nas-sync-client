#[cfg(target_os = "linux")]
use super::PanelLabels;
use super::{NoticeLabels, TrayLabels};
use crate::client::Status;

pub(super) const TRAY: TrayLabels = TrayLabels {
    summary: "Summary",
    open: "Open NAS Sync",
    pause: "Pause sync",
    resume: "Resume sync",
    quit: "Quit",
    status,
};

pub(super) const NOTICES: NoticeLabels = NoticeLabels {
    conflict: "Sync conflict",
    failed: "File not synced",
    unreachable: "NAS unreachable",
    resume_sync: "Sync will resume when the NAS will be available again",
    more_files: |first, count| format!("{first} and {count} more files"),
};

#[cfg(target_os = "linux")]
pub(super) const PANEL: PanelLabels = PanelLabels {
    menu: "Menu",
    file: "File",
    folder: "Sync",
    action: "Operation",
    time: "Date",
    empty: "No updated files",
    actions,
    installed: "Icon in the top bar installed",
    at_login: "Visible from the next login to the session",
};

#[cfg(target_os = "linux")]
fn actions(action: &str) -> &'static str {
    match action {
        "added" => "Added",
        "modified" => "Modified",
        "deleted" => "Deleted",
        _ => "Not synced",
    }
}

fn status(status: Status) -> &'static str {
    match status {
        Status::Unconfigured => "NAS not connected",
        Status::Paused => "Sync paused",
        Status::Connecting => "Connecting to the NAS",
        Status::Disconnected => "NAS unreachable",
        Status::Syncing => "Syncing",
        Status::Synced => "Synced",
        Status::Error => "Sync errors",
    }
}
