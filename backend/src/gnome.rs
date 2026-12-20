//! Installs the GNOME extension for the user and turns it on and off. A shell already running finds a
//! new extension only at the next login.

use crate::{error::ClientError, storage, system_command, tray};
use std::{
    fs, io,
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

const UUID: &str = "nas-sync@nasos.com";
const ENABLED: &str = "enabled-extensions";
const DISABLED: &str = "disabled-extensions";
const TIMEOUT: Duration = Duration::from_secs(5);

/// The GNOME the extension was tried on. On the others it waits for the choice of the user.
const TRIED: u32 = 48;

const FILES: [(&str, &str); 3] = [
    ("metadata.json", include_str!("../gnome/metadata.json")),
    ("extension.js", include_str!("../gnome/extension.js")),
    ("stylesheet.css", include_str!("../gnome/stylesheet.css")),
];

pub struct Extension {
    folder: PathBuf,
    gsettings: PathBuf,
}

/// The list in the text of a GVariant. Anything but plain identities is refused, so the extensions
/// of the user are never written back changed.
fn parse(text: &str) -> Option<Vec<String>> {
    let text = text.trim();
    let inner = text
        .strip_prefix("@as ")
        .unwrap_or(text)
        .strip_prefix('[')?
        .strip_suffix(']')?;
    if inner.trim().is_empty() {
        return Some(Vec::new());
    }
    inner
        .split(',')
        .map(|item| {
            let item = item.trim().strip_prefix('\'')?.strip_suffix('\'')?;
            let plain = !item.is_empty() && !item.contains(['\'', '"', '\\']);
            plain.then(|| item.to_owned())
        })
        .collect()
}

fn written(list: &[String]) -> String {
    let items: Vec<String> = list.iter().map(|item| format!("'{item}'")).collect();
    format!("[{}]", items.join(", "))
}

fn run(program: &Path, arguments: &[&str]) -> Option<String> {
    let mut command = Command::new(program);
    command.args(arguments);
    system_command::outside_appimage(&mut command);
    String::from_utf8(system_command::output(&mut command, TIMEOUT)?).ok()
}

/// The major version in `text`, the answer of `gnome-shell --version`.
fn major(text: &str) -> Option<u32> {
    text.split_whitespace()
        .find_map(|word| word.split('.').next()?.parse().ok())
}

/// Whether the extension names `version` among those it works with.
fn known(version: u32) -> bool {
    let metadata: serde_json::Value = serde_json::from_str(FILES[0].1).unwrap_or_default();
    metadata["shell-version"]
        .as_array()
        .is_some_and(|versions| versions.contains(&version.to_string().into()))
}

/// The version of the desktop in use, when it is GNOME.
fn version() -> Option<u32> {
    std::env::var("XDG_CURRENT_DESKTOP")
        .is_ok_and(|desktop| desktop.split(':').any(|name| name == "GNOME"))
        .then(|| run(Path::new("gnome-shell"), &["--version"]))
        .flatten()
        .and_then(|text| major(&text))
}

/// Whether the desktop in use is a GNOME the extension works with.
pub fn supported() -> bool {
    version().is_some_and(known)
}

/// Whether the extension is installed together with the client on the desktop in use.
pub fn installed_by_default() -> bool {
    version() == Some(TRIED)
}

impl Extension {
    /// The extension in the data folder of the user, `~/.local/share`.
    pub fn new(data: &Path) -> Self {
        Self {
            folder: data.join("gnome-shell/extensions").join(UUID),
            gsettings: PathBuf::from("gsettings"),
        }
    }

    fn change(&self, key: &str, wanted: bool) -> Result<(), ClientError> {
        let read = || {
            run(&self.gsettings, &["get", "org.gnome.shell", key])
                .and_then(|text| parse(&text))
                .ok_or(ClientError::ExtensionNotChanged)
        };
        let mut list = read()?;
        if list.iter().any(|item| item == UUID) == wanted {
            return Ok(());
        }
        if wanted {
            list.push(UUID.to_owned());
        } else {
            list.retain(|item| item != UUID);
        }
        run(
            &self.gsettings,
            &["set", "org.gnome.shell", key, &written(&list)],
        );
        if read()? == list {
            Ok(())
        } else {
            Err(ClientError::ExtensionNotChanged)
        }
    }

    /// Writes the files that differ from those of this version.
    pub fn install(&self) -> Result<(), ClientError> {
        let texts = FILES.map(|(name, text)| (name.to_owned(), text.as_bytes()));
        let icons = tray::ICONS.map(|(name, bytes)| (format!("icons/{name}.png"), bytes));
        for (name, bytes) in texts.into_iter().chain(icons) {
            let path = self.folder.join(name);
            if fs::read(&path).ok().as_deref() != Some(bytes) {
                storage::write_bytes(&path, bytes)?;
            }
        }
        Ok(())
    }

    pub fn enable(&self) -> Result<(), ClientError> {
        self.install()?;
        self.change(DISABLED, false)?;
        self.change(ENABLED, true)
    }

    pub fn disable(&self) -> Result<(), ClientError> {
        self.change(ENABLED, false)?;
        match fs::remove_dir_all(&self.folder) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                Err(ClientError::ExtensionNotChanged)
            }
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
#[path = "../tests/gnome/mod.rs"]
mod tests;
