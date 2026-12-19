use super::*;
use crate::{
    client::{LinkView, Status, SyncView},
    history::Direction,
    settings::Settings,
    test_support::Scratch,
};
use std::time::Duration;

fn snapshot(paused: bool, linked: bool) -> Snapshot {
    let settings = Settings::default();
    Snapshot {
        status: if paused {
            Status::Paused
        } else {
            Status::Synced
        },
        problem: None,
        link: linked.then(|| LinkView {
            name: "PC".into(),
            host: "nas.local".into(),
            port: 443,
            fingerprint: String::new(),
        }),
        paused,
        syncs: vec![SyncView {
            id: "f-1".into(),
            name: "Foto".into(),
            nas_path: String::new(),
            nas_label: String::new(),
            pc_path: String::new(),
            mode: "two-way".into(),
            state: "synced".into(),
            progress: None,
            last_sync: None,
        }],
        preferences: settings.preferences(),
        appearance: settings.appearance,
    }
}

fn entry(folder: &str, action: &str) -> Entry {
    Entry {
        time: "2026-12-19T00:44:06Z".into(),
        folder: folder.into(),
        path: "2026/a.jpg".into(),
        action: action.into(),
        direction: Direction::Upload,
        conflict: false,
        sent: true,
    }
}

#[test]
fn the_extension_is_told_the_state_the_files_and_the_commands() {
    let entries = [entry("f-1", "added"), entry("gone", "failed")];
    let shown: serde_json::Value =
        serde_json::from_str(&view(&snapshot(false, true), &entries)).unwrap();
    assert_eq!(shown["icon"], "synced");
    assert_eq!(shown["status"], "Sincronizzato");
    assert_eq!(
        shown["entries"],
        json!([
            { "file": "a.jpg", "folder": "Foto", "action": "Aggiunto", "time": "2026-12-19T00:44:06Z" },
            { "file": "a.jpg", "folder": "", "action": "Non sincronizzato", "time": "2026-12-19T00:44:06Z" },
        ])
    );
    let commands = |paused, linked| -> Vec<(String, bool)> {
        let view = view(&snapshot(paused, linked), &[]);
        let shown: serde_json::Value = serde_json::from_str(&view).unwrap();
        shown["commands"]
            .as_array()
            .unwrap()
            .iter()
            .map(|one| {
                let name = one["command"].as_str().unwrap().to_owned();
                (name, one["enabled"] == true)
            })
            .collect()
    };
    let named = |names: [(&str, bool); 3]| names.map(|(name, on)| (name.to_owned(), on));
    assert_eq!(
        commands(false, true),
        named([("open", true), ("pause", true), ("quit", true)])
    );
    assert_eq!(
        commands(true, false),
        named([("open", true), ("resume", false), ("quit", true)])
    );
}

#[test]
fn the_extension_speaks_the_language_of_the_client() {
    for (locale, words) in [
        ("it", ["Aggiunto", "Modificato", "Eliminato"]),
        ("en", ["Added", "Modified", "Deleted"]),
    ] {
        let mut snapshot = snapshot(false, true);
        snapshot.appearance.locale = locale.into();
        let entries = ["added", "modified", "deleted"].map(|action| entry("f-1", action));
        let shown = view(&snapshot, &entries);
        assert!(words.iter().all(|word| shown.contains(word)));
    }
}

#[tokio::test]
async fn an_extension_gets_each_new_state_and_gives_its_commands() {
    let scratch = Scratch::new("panel");
    let (sender, mut commands) = mpsc::unbounded_channel();
    let panel = Panel::new(Some(scratch.0.clone()), sender);
    let socket = scratch.0.join(SOCKET);
    fs::write(&socket, "left by a client that was killed").unwrap();
    panel.publish("first".into());
    panel.start().unwrap();
    assert!(!panel.connected());

    let stream = UnixStream::connect(&socket).await.unwrap();
    let (reader, mut writer) = stream.into_split();
    let mut lines = BufReader::new(reader).lines();
    assert_eq!(lines.next_line().await.unwrap().unwrap(), "first");
    assert!(panel.connected());
    panel.publish("first".into());
    panel.publish("second".into());
    assert_eq!(lines.next_line().await.unwrap().unwrap(), "second");

    writer
        .write_all(b"open\nunknown\npause\nresume\nquit\n")
        .await
        .unwrap();
    for command in [
        Command::Open,
        Command::Pause,
        Command::Resume,
        Command::Quit,
    ] {
        assert_eq!(commands.recv().await, Some(command));
    }

    panel.stop();
    assert_eq!(lines.next_line().await.unwrap(), None);
    assert!(!socket.exists());
    let gone = async {
        while panel.connected() {
            tokio::task::yield_now().await;
        }
    };
    tokio::time::timeout(Duration::from_secs(5), gone)
        .await
        .unwrap();
}

#[tokio::test]
async fn without_a_runtime_folder_nothing_listens() {
    let (sender, _commands) = mpsc::unbounded_channel();
    let panel = Panel::new(None, sender);
    assert!(panel.start().is_err());
    panel.stop();
}
