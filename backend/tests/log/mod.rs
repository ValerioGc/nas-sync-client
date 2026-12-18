use super::*;
use crate::test_support::Scratch;

#[test]
fn a_timestamp_becomes_a_date() {
    assert_eq!(utc(0), "1970-01-01T00:00:00Z");
    assert_eq!(utc(951_782_400), "2000-02-29T00:00:00Z");
    assert_eq!(utc(1_797_633_965), "2026-12-18T22:46:05Z");
    assert_eq!(utc(4_107_542_399), "2100-02-28T23:59:59Z");
}

#[test]
fn a_topic_is_written_only_when_it_changes() {
    let scratch = Scratch::new("log");
    let log = Log::new(&scratch.0.join("new"));
    log.changed("state", "Synced".into());
    log.changed("state", "Synced".into());
    log.changed("address", "Synced".into());
    log.changed("state", "Error\nagain".into());
    let text = fs::read_to_string(log.path()).unwrap();
    let lines: Vec<&str> = text.lines().map(|line| &line[21..]).collect();
    assert_eq!(
        lines,
        ["state: Synced", "address: Synced", "state: Error again"]
    );
}

#[test]
fn a_full_log_is_set_aside() {
    let scratch = Scratch::new("log");
    let log = Log::new(&scratch.0);
    fs::write(log.path(), vec![b'x'; MAX_BYTES as usize + 1]).unwrap();
    log.write("fresh");
    assert!(scratch.0.join("client.log.old").is_file());
    assert!(fs::metadata(log.path()).unwrap().len() < 100);
}

#[test]
fn a_log_that_cannot_be_written_is_ignored() {
    let scratch = Scratch::new("log");
    let log = Log::new(&scratch.0);
    fs::create_dir(log.path()).unwrap();
    log.write("lost");
}
