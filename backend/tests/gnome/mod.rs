use super::*;
use crate::test_support::Scratch;
use std::os::unix::fs::PermissionsExt;

/// An extension whose settings are files, with the lists of the user already there.
fn extension(scratch: &Scratch, enabled: &str) -> Extension {
    let program = scratch.0.join("gsettings");
    let script = r#"#!/bin/sh
file="$(dirname "$0")/$3"
if [ "$1" = get ]; then cat "$file"; else printf '%s' "$4" > "$file"; fi
"#;
    fs::write(&program, script).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o700)).unwrap();
    fs::write(scratch.0.join(ENABLED), enabled).unwrap();
    fs::write(scratch.0.join(DISABLED), format!("['{UUID}']")).unwrap();
    Extension {
        gsettings: program,
        ..Extension::new(&scratch.0)
    }
}

#[test]
fn the_extension_joins_and_leaves_those_of_the_user() {
    let scratch = Scratch::new("gnome");
    let extension = extension(&scratch, "['dock@x.com', 'Vitals@y.com']");
    let list = |key: &str| fs::read_to_string(scratch.0.join(key)).unwrap();
    for _ in 0..2 {
        extension.enable().unwrap();
        assert_eq!(
            list(ENABLED),
            format!("['dock@x.com', 'Vitals@y.com', '{UUID}']")
        );
        assert_eq!(list(DISABLED), "[]");
    }
    for name in [
        "metadata.json",
        "extension.js",
        "stylesheet.css",
        "icons/synced.png",
    ] {
        assert!(extension.folder.join(name).is_file());
    }
    fs::write(extension.folder.join("extension.js"), "old").unwrap();
    extension.install().unwrap();
    assert_eq!(
        fs::read_to_string(extension.folder.join("extension.js")).unwrap(),
        FILES[1].1
    );
    for _ in 0..2 {
        extension.disable().unwrap();
        assert_eq!(list(ENABLED), "['dock@x.com', 'Vitals@y.com']");
        assert!(!extension.folder.exists());
    }
}

#[test]
fn a_list_that_is_not_understood_is_left_as_it_is() {
    let scratch = Scratch::new("gnome-odd");
    let odd = r#"["it's@x.com"]"#;
    let extension = extension(&scratch, odd);
    assert_eq!(extension.enable(), Err(ClientError::ExtensionNotChanged));
    assert_eq!(fs::read_to_string(scratch.0.join(ENABLED)).unwrap(), odd);
    let missing = Extension {
        gsettings: scratch.0.join("missing"),
        ..extension
    };
    assert_eq!(missing.disable(), Err(ClientError::ExtensionNotChanged));

    assert_eq!(parse("@as []\n"), Some(Vec::new()));
    for text in ["", "['a', b]", "['']", "['a\\'b']", "'a'"] {
        assert_eq!(parse(text), None);
    }
}

#[test]
fn only_the_versions_of_the_shell_it_names_are_supported() {
    assert_eq!(major("GNOME Shell 48.7\n"), Some(TRIED));
    assert_eq!(major("GNOME Shell 45.rc"), Some(45));
    assert_eq!(major("unknown"), None);
    assert!(known(TRIED) && known(45));
    assert!(!known(44));
    let metadata: serde_json::Value = serde_json::from_str(FILES[0].1).unwrap();
    assert_eq!(metadata["uuid"], UUID);
}
