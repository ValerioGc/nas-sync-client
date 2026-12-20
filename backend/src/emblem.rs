//! Shows in the file manager of the desktop which folders are in sync. The icon of each one becomes
//! that of the theme with a badge at the lower right.
//!
//! The icon is an attribute GNOME keeps for the user (`metadata::custom-icon`), out of the folder, so
//! nothing more is synced. An icon chosen by the user is never replaced.

use crate::{known, storage, system_command};
use reqwest::Url;
use std::{
    collections::{BTreeSet, HashMap},
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

const CUSTOM: &str = "metadata::custom-icon";
const STANDARD: &str = "standard::icon";
const TIMEOUT: Duration = Duration::from_secs(5);

/// Themes an icon is looked for in after the one in use and those it inherits.
const FALLBACK_THEMES: [&str; 2] = ["Adwaita", "hicolor"];

/// The two arrows of a sync on a disc, over the lower right of a 256 pixel icon.
const BADGE: &str = r##"<g transform="translate(144 144)"><circle cx="52" cy="52" r="52" fill="#fff"/><circle cx="52" cy="52" r="45" fill="#4c7df0"/><path transform="translate(22 22) scale(2.5)" fill="none" stroke="#fff" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round" d="M4 11a8 8 0 0 1 14-4.5L20 9M20 4v5h-5M20 13a8 8 0 0 1-14 4.5L4 15M4 20v-5h5"/></g>"##;

pub struct Emblems {
    /// The icons written here, named after their content.
    icons: PathBuf,
    /// The folders marked, to give them back their icon once they are no longer in sync.
    record: PathBuf,
    /// Where the icon themes are.
    themes: Vec<PathBuf>,
    gio: PathBuf,
    gsettings: PathBuf,
}

fn run(program: &Path, arguments: &[&str]) -> Option<String> {
    let mut command = Command::new(program);
    command.args(arguments);
    system_command::outside_appimage(&mut command);
    String::from_utf8(system_command::output(&mut command, TIMEOUT)?).ok()
}

/// Has the open windows of the file manager read the icon of a folder again. They follow the folder
/// and not its attributes, so its permissions are written again as they are.
fn announce(folder: &str) {
    if let Ok(metadata) = fs::metadata(folder) {
        let _ = fs::set_permissions(folder, metadata.permissions());
    }
}

/// The value of an attribute in the answer of `gio info`.
fn attribute<'a>(info: &'a str, name: &str) -> Option<&'a str> {
    info.lines()
        .find_map(|line| line.trim().strip_prefix(name)?.strip_prefix(": "))
}

/// The values of one key in each section of an `index.theme`.
fn values<'a>(index: &'a str, wanted: &str) -> HashMap<&'a str, &'a str> {
    let mut section = "";
    let mut found = HashMap::new();
    for line in index.lines().map(str::trim) {
        if let Some(name) = line
            .strip_prefix('[')
            .and_then(|line| line.strip_suffix(']'))
        {
            section = name;
        } else if let Some((key, value)) = line.split_once('=') {
            if key.trim() == wanted {
                found.insert(section, value.trim());
            }
        }
    }
    found
}

/// The largest drawing of an icon in one theme folder.
fn largest(theme: &Path, index: &str, name: &str) -> Option<PathBuf> {
    let sizes = values(index, "Size");
    let limits = values(index, "MaxSize");
    sizes
        .iter()
        .filter_map(|(section, size)| {
            let size = limits.get(section).unwrap_or(size).parse::<u32>().ok()?;
            ["svg", "png"]
                .iter()
                .map(|extension| theme.join(section).join(format!("{name}.{extension}")))
                .find(|path| path.is_file())
                .map(|path| (size, path))
        })
        .max()
        .map(|(_, path)| path)
}

fn composed(icon: &Path) -> Option<String> {
    let bytes = fs::read(icon).ok()?;
    let kind = match icon.extension()?.to_str()? {
        "svg" => "svg+xml",
        _ => "png",
    };
    let content = base64(&bytes);
    Some(format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="256" height="256" viewBox="0 0 256 256"><image width="256" height="256" href="data:image/{kind};base64,{content}"/>{BADGE}</svg>"#
    ))
}

fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let group = chunk
            .iter()
            .chain([&0, &0])
            .take(3)
            .fold(0_usize, |group, byte| group << 8 | usize::from(*byte));
        for place in 0..4 {
            text.push(if place <= chunk.len() {
                char::from(ALPHABET[group >> (18 - 6 * place) & 63])
            } else {
                '='
            });
        }
    }
    text
}

impl Emblems {
    /// `config` and `data` are the folders of the application.
    pub fn new(config: &Path, data: &Path) -> Self {
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let user = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| home.as_ref().map(|home| home.join(".local/share")));
        let system = std::env::var("XDG_DATA_DIRS")
            .ok()
            .filter(|folders| !folders.is_empty())
            .unwrap_or_default();
        let themes = home
            .map(|home| home.join(".icons"))
            .into_iter()
            .chain(user.map(|user| user.join("icons")))
            .chain(
                system
                    .split(':')
                    .chain(["/usr/local/share", "/usr/share"])
                    .filter(|folder| !folder.is_empty())
                    .map(|folder| Path::new(folder).join("icons")),
            )
            .collect();
        Self {
            icons: data.join("folder-icons"),
            record: config.join("marked.json"),
            themes,
            gio: PathBuf::from("gio"),
            gsettings: PathBuf::from("gsettings"),
        }
    }

    /// The themes in the order they are searched, the one in use first.
    fn theme_names(&self) -> Vec<String> {
        let current = run(
            &self.gsettings,
            &["get", "org.gnome.desktop.interface", "icon-theme"],
        )
        .map(|theme| theme.trim().trim_matches('\'').to_owned());
        let mut names: Vec<String> = current.into_iter().collect();
        let mut next = 0;
        while let Some(name) = names.get(next).cloned() {
            next += 1;
            for folder in &self.themes {
                let index = fs::read_to_string(folder.join(&name).join("index.theme"));
                let Ok(index) = index else { continue };
                let inherited = values(&index, "Inherits");
                for parent in inherited.get("Icon Theme").unwrap_or(&"").split(',') {
                    let parent = parent.trim();
                    if !parent.is_empty() && !names.iter().any(|name| name == parent) {
                        names.push(parent.to_owned());
                    }
                }
            }
        }
        names.extend(FALLBACK_THEMES.map(str::to_owned));
        names
    }

    /// The drawing the themes have for the first of `icons` they know.
    fn drawing(&self, themes: &[String], icons: &str) -> Option<PathBuf> {
        let icons: Vec<&str> = icons
            .split(',')
            .map(str::trim)
            .filter(|icon| !icon.ends_with("-symbolic"))
            .collect();
        themes.iter().find_map(|theme| {
            icons.iter().find_map(|icon| {
                self.themes.iter().find_map(|folder| {
                    let theme = folder.join(theme);
                    let index = fs::read_to_string(theme.join("index.theme")).ok()?;
                    largest(&theme, &index, icon)
                })
            })
        })
    }

    fn info(&self, folder: &str) -> Option<String> {
        let attributes = format!("{STANDARD},{CUSTOM}");
        run(&self.gio, &["info", "-a", &attributes, folder])
    }

    /// Whether an icon is one of those written here.
    fn own(&self, icon: &str) -> bool {
        Url::parse(icon)
            .ok()
            .and_then(|icon| icon.to_file_path().ok())
            .is_some_and(|icon| icon.starts_with(&self.icons))
    }

    /// Gives a folder its icon back. False when it has to be tried again.
    fn clear(&self, folder: &str) -> bool {
        if !Path::new(folder).is_dir() {
            return true;
        }
        let Some(info) = self.info(folder) else {
            return false;
        };
        if !attribute(&info, CUSTOM).is_some_and(|icon| self.own(icon)) {
            return true;
        }
        let cleared = run(&self.gio, &["set", "-d", folder, CUSTOM]).is_some();
        announce(folder);
        cleared
    }

    /// Gives a folder the icon with the badge. Nothing when the icon is of the user or not known.
    fn set(&self, folder: &str, themes: &[String]) -> Option<()> {
        let info = self.info(folder)?;
        let current = attribute(&info, CUSTOM);
        if current.is_some_and(|icon| !self.own(icon)) {
            return None;
        }
        let drawing = self.drawing(themes, attribute(&info, STANDARD)?)?;
        let content = composed(&drawing)?;
        // A new name for each content, or the file manager would keep the icon of the old theme.
        let file = self
            .icons
            .join(format!("{:016x}.svg", known::hash(&content)));
        if !file.is_file() {
            storage::write_bytes(&file, content.as_bytes()).ok()?;
        }
        let icon = Url::from_file_path(&file).ok()?;
        if current != Some(icon.as_str()) {
            run(&self.gio, &["set", folder, CUSTOM, icon.as_str()])?;
            announce(folder);
        }
        Some(())
    }

    /// Marks these folders and no other.
    pub fn mark(&self, folders: &[PathBuf]) {
        let wanted: BTreeSet<String> = folders
            .iter()
            .filter(|folder| folder.is_dir())
            .filter_map(|folder| folder.to_str().map(str::to_owned))
            .collect();
        let marked = storage::read::<BTreeSet<String>>(&self.record)
            .ok()
            .flatten()
            .unwrap_or_default();
        let mut record = wanted.clone();
        record.extend(
            marked
                .into_iter()
                .filter(|folder| !wanted.contains(folder) && !self.clear(folder)),
        );
        // Written before the icons change, so none is forgotten when the client stops half way.
        if storage::write(&self.record, &record).is_err() || wanted.is_empty() {
            return;
        }
        let themes = self.theme_names();
        for folder in &wanted {
            self.set(folder, &themes);
        }
    }
}

#[cfg(test)]
#[path = "../tests/emblem/mod.rs"]
mod tests;
