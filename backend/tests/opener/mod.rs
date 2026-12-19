use super::*;
use crate::test_support::Scratch;

#[test]
fn only_a_folder_that_is_there_is_opened() {
    let scratch = Scratch::new("opener");
    let file = scratch.0.join("a.txt");
    std::fs::write(&file, "a").unwrap();
    for path in [Path::new("relative"), &scratch.0.join("missing"), &file] {
        assert_eq!(open(path), Err(ClientError::FolderNotOpened));
    }
}

#[cfg(unix)]
#[test]
fn a_file_manager_that_fails_is_reported() {
    let scratch = Scratch::new("opener-failed");
    assert_eq!(open_with("true", &scratch.0), Ok(()));
    for program in ["false", "/missing/file-manager"] {
        assert_eq!(
            open_with(program, &scratch.0),
            Err(ClientError::FolderNotOpened)
        );
    }
}
