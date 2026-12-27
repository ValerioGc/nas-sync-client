use super::*;
use crate::test_support::Scratch;
use std::os::unix::fs::{MetadataExt, PermissionsExt};

/// A `gio` that keeps the icon of each folder in a file beside it.
const GIO: &str = r#"#!/bin/sh
case "$1 $2" in
  "info -a")
    echo "attributes:"
    echo "  standard::icon: inode-directory, folder, folder-symbolic"
    if [ -f "$4.icon" ]; then echo "  metadata::custom-icon: $(cat "$4.icon")"; fi ;;
  "set -d") rm -f "$3.icon" ;;
  *) printf '%s' "$4" > "$2.icon" ;;
esac
"#;

const THEME: &str = "[Icon Theme]\nInherits=base\n\n[places/16]\nSize=16\n\n[places/scalable]\nSize=64\nMaxSize=512\nType=Scalable\n";

struct Desktop {
    scratch: Scratch,
    emblems: Emblems,
}

/// Another process writes the program, since a test running a command at the same moment would keep
/// it open and the system refuses to start a file open for writing.
fn program(path: &Path, script: &str) {
    let draft = path.with_extension("draft");
    fs::write(&draft, script).unwrap();
    let installed = Command::new("install")
        .args(["-m", "700"])
        .args([&draft, path])
        .status();
    assert!(installed.unwrap().success());
}

impl Desktop {
    fn new(name: &str) -> Self {
        let scratch = Scratch::new(name);
        let root = scratch.0.clone();
        for theme in ["mine", "base"] {
            for size in ["16", "scalable"] {
                fs::create_dir_all(root.join("icons").join(theme).join("places").join(size))
                    .unwrap();
            }
            fs::write(root.join("icons").join(theme).join("index.theme"), THEME).unwrap();
        }
        fs::write(root.join("icons/base/places/16/folder.svg"), "small").unwrap();
        fs::write(root.join("icons/base/places/scalable/folder.svg"), "large").unwrap();
        program(&root.join("gio"), GIO);
        program(&root.join("gsettings"), "#!/bin/sh\necho \"'mine'\"\n");
        let emblems = Emblems {
            themes: vec![root.join("missing"), root.join("icons")],
            gio: root.join("gio"),
            gsettings: root.join("gsettings"),
            ..Emblems::new(&root.join("config"), &root.join("my data"))
        };
        Self { scratch, emblems }
    }

    fn folder(&self, name: &str) -> PathBuf {
        let folder = self.scratch.0.join(name);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    fn icon(&self, name: &str) -> Option<String> {
        fs::read_to_string(self.scratch.0.join(format!("{name}.icon"))).ok()
    }

    fn drawn(&self, name: &str) -> String {
        let icon = Url::parse(&self.icon(name).unwrap()).unwrap();
        fs::read_to_string(icon.to_file_path().unwrap()).unwrap()
    }
}

#[test]
fn a_folder_has_the_badge_for_as_long_as_it_is_in_sync() {
    let desktop = Desktop::new("emblem");
    let (photos, notes) = (desktop.folder("photos"), desktop.folder("my notes"));

    desktop.emblems.mark(&[photos.clone(), notes.clone()]);
    for name in ["photos", "my notes"] {
        assert!(desktop.icon(name).unwrap().contains("my%20data"));
        let drawn = desktop.drawn(name);
        assert!(drawn.contains(&base64(b"large")), "{drawn}");
        assert!(drawn.contains(BADGE));
    }

    desktop
        .emblems
        .mark(&[notes, desktop.scratch.0.join("gone")]);
    assert_eq!(desktop.icon("photos"), None);
    assert!(desktop.icon("my notes").is_some());

    desktop.emblems.mark(&[]);
    assert_eq!(desktop.icon("my notes"), None);
}

#[test]
fn the_icon_follows_the_theme() {
    let desktop = Desktop::new("emblem-theme");
    let folder = [desktop.folder("photos")];
    desktop.emblems.mark(&folder);
    let before = desktop.icon("photos");

    let own = desktop.scratch.0.join("icons/mine/places/16/folder.png");
    fs::write(own, "mine").unwrap();
    desktop.emblems.mark(&folder);
    assert_ne!(desktop.icon("photos"), before);
    let drawn = desktop.drawn("photos");
    assert!(drawn.contains(&format!("data:image/png;base64,{}", base64(b"mine"))));
}

#[test]
fn an_icon_chosen_by_the_user_is_never_touched() {
    let desktop = Desktop::new("emblem-user");
    let folder = [desktop.folder("photos")];
    let chosen = desktop.scratch.0.join("photos.icon");
    for icon in ["file:///home/me/cat.png", "cat.png"] {
        fs::write(&chosen, icon).unwrap();
        desktop.emblems.mark(&folder);
        assert_eq!(desktop.icon("photos").as_deref(), Some(icon));
        desktop.emblems.mark(&[]);
        assert_eq!(desktop.icon("photos").as_deref(), Some(icon));
    }
}

#[test]
fn a_mark_that_could_not_be_removed_is_tried_again() {
    let desktop = Desktop::new("emblem-again");
    desktop.emblems.mark(&[desktop.folder("photos")]);
    program(&desktop.emblems.gio, "#!/bin/sh\nexit 1\n");
    desktop.emblems.mark(&[]);
    assert!(desktop.icon("photos").is_some());

    program(&desktop.emblems.gio, GIO);
    desktop.emblems.mark(&[]);
    assert_eq!(desktop.icon("photos"), None);
}

#[test]
fn a_desktop_without_the_tools_or_the_icon_changes_nothing() {
    let desktop = Desktop::new("emblem-none");
    let folder = [desktop.folder("photos")];
    fs::remove_dir_all(desktop.scratch.0.join("icons")).unwrap();
    let themes = Emblems {
        themes: vec![desktop.scratch.0.join("icons")],
        ..desktop.emblems
    };
    themes.mark(&folder);
    let bare = Emblems {
        gio: PathBuf::from("/nonexistent/gio"),
        ..themes
    };
    bare.mark(&folder);
    assert!(!desktop.scratch.0.join("photos.icon").exists());
}

#[test]
fn bytes_are_written_in_base64() {
    for (bytes, text) in [
        (&b""[..], ""),
        (b"f", "Zg=="),
        (b"fo", "Zm8="),
        (b"foo", "Zm9v"),
        (b"\xff\xfe\xfd\xfc", "//79/A=="),
    ] {
        assert_eq!(base64(bytes), text);
    }
}

#[test]
fn the_folder_reports_a_change_of_its_icon_and_keeps_its_permissions() {
    let desktop = Desktop::new("emblem-announce");
    let folder = desktop.folder("photos");
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o750)).unwrap();
    let mut before = fs::metadata(&folder).unwrap();
    for wanted in [vec![folder.clone()], Vec::new()] {
        std::thread::sleep(Duration::from_millis(20));
        desktop.emblems.mark(&wanted);
        let after = fs::metadata(&folder).unwrap();
        let changed = |folder: &fs::Metadata| (folder.ctime(), folder.ctime_nsec());
        assert!(changed(&after) > changed(&before));
        assert_eq!(after.mode(), before.mode());
        assert_eq!(after.modified().unwrap(), before.modified().unwrap());
        before = after;
    }
}
