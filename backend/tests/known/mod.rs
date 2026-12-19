use super::*;
use crate::history::Direction;
use crate::test_support::Scratch;

fn labelled(known: &mut Known, action: &str, path: &str) -> String {
    let mut entry = Entry {
        time: "t".into(),
        folder: "../f-1".into(),
        path: path.into(),
        action: action.into(),
        direction: Direction::Download,
        conflict: false,
        sent: false,
    };
    known.label(&mut entry);
    entry.action
}

#[test]
fn a_file_is_added_once_and_modified_until_it_is_deleted() {
    let scratch = Scratch::new("known");
    let directory = scratch.0.join("known");
    let mut known = Known::new(directory.clone());
    assert!(!known.has("../f-1"));
    assert_eq!(labelled(&mut known, "modified", "a.jpg"), "modified");

    known.learn("../f-1", ["old.jpg"]);
    assert_eq!(labelled(&mut known, "modified", "old.jpg"), "modified");
    assert_eq!(labelled(&mut known, "modified", "a.jpg"), "added");
    assert_eq!(labelled(&mut known, "modified", "a.jpg"), "modified");
    assert_eq!(labelled(&mut known, "deleted", "a.jpg"), "deleted");
    assert_eq!(labelled(&mut known, "failed", "b.jpg"), "failed");

    let mut restarted = Known::new(directory.clone());
    assert!(restarted.has("../f-1"));
    assert_eq!(labelled(&mut restarted, "modified", "old.jpg"), "modified");
    assert_eq!(labelled(&mut restarted, "modified", "a.jpg"), "added");

    let files: Vec<_> = fs::read_dir(&directory).unwrap().flatten().collect();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].metadata().unwrap().len(), 16);
}

#[test]
fn a_file_cut_short_is_read_up_to_its_last_whole_record() {
    let scratch = Scratch::new("known-cut");
    let mut known = Known::new(scratch.0.clone());
    known.learn("../f-1", ["a.jpg"]);
    let path = known.path("../f-1");
    let mut bytes = fs::read(&path).unwrap();
    bytes.extend([1, 2, 3]);
    fs::write(&path, bytes).unwrap();

    let mut restarted = Known::new(scratch.0.clone());
    assert!(restarted.has("../f-1"));
    assert_eq!(fs::metadata(&path).unwrap().len(), 8);
    assert_eq!(labelled(&mut restarted, "modified", "a.jpg"), "modified");
}

#[test]
fn a_folder_no_longer_synced_is_forgotten() {
    let scratch = Scratch::new("known-forgotten");
    let mut known = Known::new(scratch.0.clone());
    known.learn("f-1", ["a.jpg"]);
    known.learn("f-2", ["a.jpg"]);
    known.retain_folders(&["f-2".to_owned()]);
    assert!(!known.has("f-1"));
    assert!(known.has("f-2"));
    assert_eq!(fs::read_dir(&scratch.0).unwrap().count(), 1);
}
