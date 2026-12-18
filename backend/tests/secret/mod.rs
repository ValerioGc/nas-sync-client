use super::*;

#[test]
fn the_memory_store_keeps_and_forgets_the_key() {
    let memory = Memory::default();
    assert_eq!(memory.load(), Ok(None));
    memory.save("key").unwrap();
    assert_eq!(memory.load(), Ok(Some("key".to_owned())));
    memory.forget().unwrap();
    assert_eq!(memory.load(), Ok(None));
}

#[test]
fn a_key_is_stored_on_one_line_and_read_back() {
    let key = "-----BEGIN PRIVATE KEY-----\nAAAA\nBBBB\n-----END PRIVATE KEY-----";
    for written in [
        key.to_owned(),
        format!("{key}\n"),
        key.replace('\n', "\r\n"),
    ] {
        let stored = one_line(&written);
        assert!(!stored.contains(['\n', '\r']));
        assert_eq!(several_lines(&stored), key);
    }
    assert_eq!(several_lines(key), key);
}

#[test]
#[ignore = "writes a test entry in the protected storage of the session"]
fn real_keyring_keeps_and_forgets_a_test_entry() {
    let entry = keyring::Entry::new("nas-sync-client-test", "probe").unwrap();
    let key = "-----BEGIN PRIVATE KEY-----\nAAAA\n-----END PRIVATE KEY-----";
    entry.set_password(&one_line(key)).unwrap();
    assert_eq!(several_lines(&entry.get_password().unwrap()), key);
    entry.delete_credential().unwrap();
    assert!(matches!(entry.get_password(), Err(keyring::Error::NoEntry)));
}
