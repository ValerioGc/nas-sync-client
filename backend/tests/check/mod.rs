use super::*;
use std::net::TcpListener;

#[tokio::test]
async fn the_system_resolves_the_name_of_the_nas() {
    let addresses = resolve("127.0.0.1", 22000).await.unwrap();
    assert_eq!(addresses, ["127.0.0.1:22000".parse().unwrap()]);
    let named = resolve("localhost", 22000).await.unwrap();
    assert!(named.iter().all(|address| address.ip().is_loopback()));
    assert!(resolve("", 22000).await.is_err());
}

#[tokio::test]
async fn a_port_is_reached_at_the_first_address_that_answers() {
    let open = TcpListener::bind("127.0.0.1:0").unwrap();
    let open = open.local_addr().map(|address| (open, address)).unwrap();
    let closed = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    assert_eq!(reach(&[closed, open.1]).await, Ok(open.1));
    let reason = reach(&[closed]).await.unwrap_err();
    assert!(reason.starts_with(&closed.to_string()));
}

#[test]
fn only_the_link_local_addresses_are_left_out() {
    assert!(link_local(&"[fe80::1]:22000".parse().unwrap()));
    assert!(!link_local(&"[fd00::5]:22000".parse().unwrap()));
    assert!(!link_local(&"192.168.1.15:22000".parse().unwrap()));
}
