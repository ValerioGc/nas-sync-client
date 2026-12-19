//! The state of the client for the GNOME extension, over a socket in the runtime folder of the user.
//! The client writes a line of JSON at each change and reads one command per line.

use crate::{
    client::Snapshot,
    history::Entry,
    i18n::{panel_labels, tray_labels},
    tray,
};
use serde::Serialize;
use serde_json::json;
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc, Mutex,
    },
};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::{UnixListener, UnixStream},
    sync::{mpsc, watch},
    task::{JoinHandle, JoinSet},
};

const SOCKET: &str = "nas-sync-client.sock";

/// How many files the table of the extension shows.
pub const ENTRIES: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Open,
    Pause,
    Resume,
    Quit,
}

impl Command {
    fn parse(line: &str) -> Option<Self> {
        match line.trim() {
            "open" => Some(Self::Open),
            "pause" => Some(Self::Pause),
            "resume" => Some(Self::Resume),
            "quit" => Some(Self::Quit),
            _ => None,
        }
    }
}

/// Whether the extension can be used, and whether it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PanelState {
    Unsupported,
    Inactive,
    Active,
}

/// What the extension shows, in the language of the client.
pub fn view(snapshot: &Snapshot, entries: &[Entry]) -> String {
    let locale = snapshot.appearance.locale.as_str();
    let (tray_texts, texts) = (tray_labels(locale), panel_labels(locale));
    let linked = snapshot.link.is_some();
    let (toggle, toggle_label) = if snapshot.paused {
        ("resume", tray_texts.resume)
    } else {
        ("pause", tray_texts.pause)
    };
    let rows: Vec<_> = entries
        .iter()
        .map(|entry| {
            let sync = snapshot.syncs.iter().find(|sync| sync.id == entry.folder);
            json!({
                "file": entry.path.rsplit('/').next(),
                "folder": sync.map_or("", |sync| sync.name.as_str()),
                "action": (texts.actions)(&entry.action),
                "time": entry.time,
            })
        })
        .collect();
    json!({
        "locale": locale,
        "icon": tray::icon_name(snapshot.status),
        "status": (tray_texts.status)(snapshot.status),
        "labels": {
            "menu": texts.menu,
            "file": texts.file,
            "folder": texts.folder,
            "action": texts.action,
            "time": texts.time,
            "empty": texts.empty,
        },
        "commands": [
            { "command": "open", "label": tray_texts.open, "enabled": true },
            { "command": toggle, "label": toggle_label, "enabled": linked },
            { "command": "quit", "label": tray_texts.quit, "enabled": true },
        ],
        "entries": rows,
    })
    .to_string()
}

/// Counts an extension for as long as it is connected.
struct Present(Arc<AtomicUsize>);

impl Present {
    fn new(count: Arc<AtomicUsize>) -> Self {
        count.fetch_add(1, Ordering::Relaxed);
        Self(count)
    }
}

impl Drop for Present {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

async fn attend(
    stream: UnixStream,
    mut views: watch::Receiver<String>,
    commands: mpsc::UnboundedSender<Command>,
    _present: Present,
) {
    let (reader, mut writer) = stream.into_split();
    let mut lines = BufReader::new(reader).lines();
    views.mark_changed();
    loop {
        tokio::select! {
            line = lines.next_line() => match line {
                Ok(Some(line)) => {
                    if let Some(command) = Command::parse(&line) {
                        let _ = commands.send(command);
                    }
                }
                _ => return,
            },
            changed = views.changed() => {
                if changed.is_err() {
                    return;
                }
                let view = views.borrow_and_update().clone();
                if !view.is_empty() && writer.write_all(format!("{view}\n").as_bytes()).await.is_err() {
                    return;
                }
            }
        }
    }
}

pub struct Panel {
    socket: Option<PathBuf>,
    views: watch::Sender<String>,
    commands: mpsc::UnboundedSender<Command>,
    connected: Arc<AtomicUsize>,
    task: Mutex<Option<JoinHandle<()>>>,
}

impl Panel {
    /// `runtime` is the runtime folder of the user, which only the user can enter.
    pub fn new(runtime: Option<PathBuf>, commands: mpsc::UnboundedSender<Command>) -> Self {
        Self {
            socket: runtime.map(|folder| folder.join(SOCKET)),
            views: watch::Sender::new(String::new()),
            commands,
            connected: Arc::default(),
            task: Mutex::default(),
        }
    }

    pub fn connected(&self) -> bool {
        self.connected.load(Ordering::Relaxed) > 0
    }

    pub fn publish(&self, view: String) {
        self.views.send_if_modified(|shown| {
            let changed = *shown != view;
            *shown = view;
            changed
        });
    }

    /// Listens for the extension until `stop`. Called inside the async runtime.
    pub fn start(&self) -> io::Result<()> {
        self.stop();
        let path: &Path = self.socket.as_deref().ok_or(io::ErrorKind::NotFound)?;
        let listener = UnixListener::bind(path)?;
        let (views, commands) = (self.views.clone(), self.commands.clone());
        let connected = self.connected.clone();
        let task = tokio::spawn(async move {
            let mut extensions = JoinSet::new();
            while let Ok((stream, _)) = listener.accept().await {
                while extensions.try_join_next().is_some() {}
                let present = Present::new(connected.clone());
                extensions.spawn(attend(stream, views.subscribe(), commands.clone(), present));
            }
        });
        if let Ok(mut running) = self.task.lock() {
            *running = Some(task);
        }
        Ok(())
    }

    pub fn stop(&self) {
        if let Some(task) = self.task.lock().ok().and_then(|mut task| task.take()) {
            task.abort();
        }
        if let Some(path) = &self.socket {
            let _ = fs::remove_file(path);
        }
    }
}

#[cfg(test)]
#[path = "../tests/panel/mod.rs"]
mod tests;
