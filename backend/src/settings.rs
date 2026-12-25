//! Connection, certificate and preferences in `client.json`. The private key is kept by
//! `secret.rs`.

use crate::{error::ClientError, storage};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Link {
    pub name: String,
    pub host: String,
    pub port: u16,
    pub authority: String,
    pub certificate: String,
    /// The identity of the sync engine of the NAS and the port it listens on.
    pub nas_id: String,
    pub sync_port: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub link: Option<Link>,
    pub paused: bool,
    pub notifications: bool,
    pub autostart: bool,
    /// Whether the start with the system leaves the window closed.
    pub start_minimized: bool,
    /// Nothing until it is decided. The key `panel` of the earlier versions held the old default,
    /// so it is not read.
    #[serde(rename = "topBar")]
    pub panel: Option<bool>,
    /// Bandwidth limits in KiB/s, 0 for none.
    pub max_send_kbps: u32,
    pub max_recv_kbps: u32,
    pub appearance: Appearance,
    /// The folders confirmed on this computer, by sync. Only these paths reach the engine. `None`
    /// comes from older settings, which adopt the first list of the NAS.
    pub chosen: Option<BTreeMap<String, String>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Appearance {
    pub locale: String,
    pub theme: String,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            locale: "it".to_owned(),
            theme: "dark".to_owned(),
        }
    }
}

impl Appearance {
    pub fn valid(&self) -> bool {
        matches!(self.locale.as_str(), "it" | "en")
            && matches!(self.theme.as_str(), "dark" | "light")
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            link: None,
            paused: false,
            notifications: true,
            autostart: false,
            start_minimized: true,
            panel: None,
            max_send_kbps: 0,
            max_recv_kbps: 0,
            appearance: Appearance::default(),
            chosen: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Preferences {
    pub notifications: bool,
    pub autostart: bool,
    pub start_minimized: bool,
    pub panel: bool,
    pub max_send_kbps: u32,
    pub max_recv_kbps: u32,
}

/// The highest bandwidth limit accepted, about 1 GiB/s.
pub const MAX_KBPS: u32 = 1_048_576;

impl Settings {
    pub fn preferences(&self) -> Preferences {
        Preferences {
            notifications: self.notifications,
            autostart: self.autostart,
            start_minimized: self.start_minimized,
            panel: self.panel.unwrap_or(false),
            max_send_kbps: self.max_send_kbps,
            max_recv_kbps: self.max_recv_kbps,
        }
    }

    pub fn apply(&mut self, preferences: Preferences) -> Result<(), ClientError> {
        if preferences.max_send_kbps > MAX_KBPS || preferences.max_recv_kbps > MAX_KBPS {
            return Err(ClientError::InvalidSync);
        }
        self.notifications = preferences.notifications;
        self.autostart = preferences.autostart;
        self.start_minimized = preferences.start_minimized;
        if self.panel.is_some() || preferences.panel {
            self.panel = Some(preferences.panel);
        }
        self.max_send_kbps = preferences.max_send_kbps;
        self.max_recv_kbps = preferences.max_recv_kbps;
        Ok(())
    }
}

pub fn path(directory: &Path) -> PathBuf {
    directory.join("client.json")
}

pub fn load(directory: &Path) -> Result<Settings, ClientError> {
    Ok(storage::read(&path(directory))?.unwrap_or_default())
}

pub fn save(directory: &Path, settings: &Settings) -> Result<(), ClientError> {
    storage::write(&path(directory), settings)
}

#[cfg(test)]
#[path = "../tests/settings/mod.rs"]
mod tests;
