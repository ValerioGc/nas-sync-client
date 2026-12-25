//! System notifications for conflicts, failures and a NAS unreachable for long, without repeats.

use crate::{history::Entry, i18n};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub title: &'static str,
    pub body: String,
}

pub fn of_entries(entries: &[Entry], locale: &str) -> Option<Notice> {
    let labels = i18n::notice_labels(locale);
    let conflicts: Vec<&Entry> = entries.iter().filter(|entry| entry.conflict).collect();
    let failed: Vec<&Entry> = entries
        .iter()
        .filter(|entry| entry.action == "failed")
        .collect();
    let (title, list) = if !conflicts.is_empty() {
        (labels.conflict, conflicts)
    } else if !failed.is_empty() {
        (labels.failed, failed)
    } else {
        return None;
    };
    let first = list[0]
        .path
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .to_owned();
    let body = match list.len() {
        1 => first,
        count => (labels.more_files)(&first, count - 1),
    };
    Some(Notice { title, body })
}

pub fn unreachable(locale: &str) -> Notice {
    let labels = i18n::notice_labels(locale);
    Notice {
        title: labels.unreachable,
        body: labels.resume_sync.to_owned(),
    }
}

/// The notification of a GNOME extension that the shell finds at the next login.
#[cfg(target_os = "linux")]
pub fn panel_at_login(locale: &str) -> Notice {
    let labels = i18n::panel_labels(locale);
    Notice {
        title: labels.installed,
        body: labels.at_login.to_owned(),
    }
}

#[cfg(test)]
#[path = "../tests/notices/mod.rs"]
mod tests;
