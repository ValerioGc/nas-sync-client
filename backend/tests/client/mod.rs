use super::{Exchange::*, *};
use crate::secret::Memory;

use crate::test_support::{
    http, https, reply, Reply, Request, Scratch, Server, CA, CLIENT, CLIENT_KEY, NAS_ID, OTHER,
    PC_ID,
};

fn remote(id: &str, state: &str) -> RemoteSync {
    RemoteSync {
        id: id.into(),
        name: "Photos".into(),
        nas_path: "v-1/Photos".into(),
        pc_path: "/home/me/Photos".into(),
        mode: "two-way".into(),
        paused: false,
        revoked: false,
        state: state.into(),
        progress: Some(40.0),
        last_sync: None,
    }
}

fn volumes() -> Vec<Choice> {
    vec![Choice {
        name: "Dati".into(),
        path: "v-1".into(),
    }]
}

#[test]
fn folders_overlap_when_one_holds_the_other() {
    assert!(overlaps(
        Path::new("/home/me"),
        Path::new("/home/me/Photos")
    ));
    assert!(overlaps(
        Path::new("/home/me/Photos"),
        Path::new("/home/me/Photos")
    ));
    assert!(!overlaps(
        Path::new("/home/me/Photos"),
        Path::new("/home/me/Photos2")
    ));
    assert!(!computer_name().is_empty());
}

#[test]
fn the_folder_of_the_nas_shows_the_name_of_its_disk() {
    assert_eq!(nas_label("v-1/Photos", &volumes()), "Dati/Photos");
    assert_eq!(nas_label("v-1", &volumes()), "Dati");
    assert_eq!(nas_label("v-9/x", &volumes()), "v-9/x");
}

#[test]
fn a_sync_shows_what_the_computer_and_the_nas_say_of_it() {
    let synced = remote("f-1", "synced");
    let state = |sync: &RemoteSync, local: Option<&FolderStatus>, exchange, paused| {
        view_of(sync, local, exchange, paused, &volumes(), true).state
    };
    assert_eq!(state(&synced, None, Connected, false), "synced");
    assert_eq!(state(&synced, None, Connected, true), "paused");
    assert_eq!(state(&synced, None, Disconnected, false), "offline");
    assert_eq!(state(&synced, None, Connecting, false), "connecting");
    let revoked = RemoteSync {
        revoked: true,
        ..synced.clone()
    };
    assert_eq!(state(&revoked, None, Connected, false), "revoked");
    let failing = FolderStatus {
        error: "no space".into(),
        ..FolderStatus::default()
    };
    assert_eq!(state(&synced, Some(&failing), Connected, false), "error");
    let busy = FolderStatus {
        state: "syncing".into(),
        global_bytes: 200,
        need_bytes: 50,
        need_files: 2,
        ..FolderStatus::default()
    };
    let view = view_of(&synced, Some(&busy), Connected, false, &volumes(), true);
    assert_eq!(
        (view.state.as_str(), view.progress),
        ("syncing", Some(75.0))
    );
    assert_eq!(view.nas_label, "Dati/Photos");
    assert_eq!(
        state(&remote("f-1", "scanning"), None, Connected, false),
        "syncing"
    );
    assert_eq!(
        state(&remote("f-1", "error"), None, Connected, false),
        "error"
    );

    assert_eq!(
        view_of(&synced, None, Connected, false, &volumes(), false).state,
        "unchosen"
    );
}

#[test]
fn a_sync_takes_only_the_folder_chosen_on_this_computer() {
    let synced = remote("f-1", "synced");
    assert!(chosen_here(None, &synced));
    let mut chosen = BTreeMap::new();
    assert!(!chosen_here(Some(&chosen), &synced));
    chosen.insert("f-1".to_owned(), synced.pc_path.clone());
    assert!(chosen_here(Some(&chosen), &synced));
    chosen.insert("f-1".to_owned(), "/somewhere/else".to_owned());
    assert!(!chosen_here(Some(&chosen), &synced));
}

#[test]
fn no_sync_takes_the_top_of_a_disk_the_home_the_system_or_the_application() {
    let own = Path::new("/home/someone/.config/com.nasos.sync");
    assert!(forbidden(Path::new("/"), &[own]));
    assert!(forbidden(Path::new("/etc/nas"), &[own]));
    assert!(forbidden(Path::new("/usr"), &[own]));
    assert!(forbidden(own, &[own]));
    assert!(forbidden(Path::new("/home/someone/.config"), &[own]));
    if let Some(home) = std::env::var_os("HOME") {
        assert!(forbidden(Path::new(&home), &[own]));
    }
    assert!(!forbidden(Path::new("/tmp/nas-sync-photos"), &[own]));
    assert!(!forbidden(
        Path::new("/home/someone/Documents/test"),
        &[own]
    ));
}

fn linked() -> Settings {
    Settings {
        link: Some(Link {
            name: "PC".into(),
            host: "127.0.0.1".into(),
            port: 443,
            authority: CA.into(),
            certificate: CLIENT.into(),
            nas_id: NAS_ID.into(),
            sync_port: 22000,
        }),
        ..Settings::default()
    }
}

#[test]
fn the_client_is_as_far_as_its_least_advanced_sync() {
    let view = |state: &str| SyncView {
        state: state.into(),
        ..view_of(&remote("f", "synced"), None, Connected, false, &[], true)
    };
    let settings = linked();
    assert_eq!(
        overall(&Settings::default(), true, None, Connected, &[]),
        (Status::Unconfigured, None)
    );
    let paused = Settings {
        paused: true,
        ..settings.clone()
    };
    assert_eq!(
        overall(&paused, true, None, Connected, &[]).0,
        Status::Paused
    );
    assert_eq!(
        overall(&settings, false, None, Connected, &[]),
        (Status::Disconnected, Some(ClientError::EngineUnavailable))
    );
    assert_eq!(
        overall(
            &settings,
            true,
            Some(ClientError::NasUnreachable),
            Connected,
            &[]
        ),
        (Status::Disconnected, Some(ClientError::NasUnreachable))
    );
    assert_eq!(
        overall(&settings, true, None, Disconnected, &[view("synced")]),
        (Status::Disconnected, Some(ClientError::NotConnected))
    );
    assert_eq!(
        overall(&settings, true, None, Connecting, &[view("synced")]),
        (Status::Connecting, None)
    );
    assert_eq!(
        overall(&settings, true, None, Disconnected, &[view("paused")]),
        (Status::Paused, None)
    );
    assert_eq!(
        overall(&settings, true, None, Disconnected, &[]).0,
        Status::Synced
    );
    assert_eq!(
        overall(
            &settings,
            true,
            None,
            Connected,
            &[view("synced"), view("syncing")]
        )
        .0,
        Status::Syncing
    );
    assert_eq!(
        overall(&settings, true, None, Connected, &[view("error")]).0,
        Status::Error
    );
    assert_eq!(
        overall(&settings, true, None, Connected, &[view("synced")]).0,
        Status::Synced
    );
}

fn nas(authority: &'static str) -> Server {
    https(move |request: &Request| {
        let sync = serde_json::json!({
            "id": "f-1", "name": "Photos", "nasPath": "v-1/Photos", "pcPath": "/tmp/nas-sync-photos",
            "mode": "two-way", "paused": request.body.contains(r#""paused":true"#), "revoked": false,
            "state": "synced",
        })
        .to_string();
        match (request.method.as_str(), request.path.as_str()) {
            (_, "/health") => reply(200, "ok"),
            (_, "/auth/ca.crt") => reply(200, authority),
            (_, "/auth/login") => Reply {
                status: 200,
                headers: vec![("Set-Cookie", "nas_session=token".to_owned())],
                body: "{}".into(),
            },
            (_, "/auth/confirm") => reply(200, r#"{"code":"once"}"#),
            (_, "/auth/clients") => reply(
                201,
                &serde_json::json!({ "certificate": CLIENT, "key": CLIENT_KEY, "authority": CA })
                    .to_string(),
            ),
            (_, "/client/sync/pair") => {
                reply(200, &format!(r#"{{"deviceId":"{NAS_ID}","port":22000}}"#))
            }
            ("GET", path) if path.starts_with("/client/sync/folders") => {
                reply(200, r#"[{"name":"Dati","path":"v-1"}]"#)
            }
            ("GET", "/client/sync/syncs") => reply(200, &format!("[{sync}]")),
            ("POST", "/client/sync/syncs") | ("PUT", "/client/sync/syncs/f-1") => reply(200, &sync),
            ("DELETE", _) => reply(204, ""),
            _ => reply(204, ""),
        }
    })
}

fn engine_api() -> Server {
    http(|request| match request.path.as_str() {
        "/rest/system/status" => reply(200, &format!(r#"{{"myID":"{PC_ID}"}}"#)),
        "/rest/config/devices" => reply(
            200,
            &format!(r#"[{{"deviceID":"{PC_ID}"}},{{"deviceID":"OLD"}}]"#),
        ),
        "/rest/config/folders" => reply(200, r#"[{"id":"stale"}]"#),
        "/rest/system/connections" => reply(
            200,
            &format!(r#"{{"connections":{{"{NAS_ID}":{{"connected":true}}}}}}"#),
        ),
        path if path.starts_with("/rest/db/status") => reply(200, r#"{"state":"idle"}"#),
        path if path.starts_with("/rest/events") => reply(
            200,
            r#"[{"id":3,"type":"RemoteChangeDetected","time":"t","data":{"folder":"f-1","type":"file","action":"added","path":"a.jpg"}}]"#,
        ),
        _ => reply(200, ""),
    })
}

#[tokio::test]
async fn a_computer_pairs_syncs_and_unpairs() {
    let gateway = nas(CA);
    let api = engine_api();
    let scratch = Scratch::new("client");
    let client = Client::new(
        scratch.0.clone(),
        Arc::new(Memory::default()),
        Some(Engine::answering(scratch.0.join("engine"), api.port)),
    );
    assert_eq!(client.snapshot().await.status, Status::Unconfigured);
    let probe = client.probe("127.0.0.1", gateway.port).await.unwrap();
    assert_eq!(
        client
            .connect(
                "127.0.0.1",
                gateway.port,
                "wrong",
                "admin",
                "secret",
                "Studio PC"
            )
            .await,
        Err(ClientError::TrustChanged)
    );
    assert_eq!(
        client
            .connect(
                "127.0.0.1",
                gateway.port,
                &probe.fingerprint,
                "admin",
                "secret",
                ""
            )
            .await,
        Err(ClientError::InvalidSync)
    );
    client
        .connect(
            "127.0.0.1",
            gateway.port,
            &probe.fingerprint,
            "admin",
            "secret",
            "Studio PC",
        )
        .await
        .unwrap();
    assert_eq!(
        settings::load(&scratch.0).unwrap().link.unwrap().nas_id,
        NAS_ID
    );

    client.tick().await;
    let snapshot = client.snapshot().await;
    assert_eq!(snapshot.status, Status::Synced);
    assert_eq!(snapshot.syncs[0].nas_label, "Dati/Photos");
    assert_eq!(snapshot.link.unwrap().name, "Studio PC");

    assert_eq!(snapshot.syncs[0].state, "unchosen");
    assert!(!api
        .calls()
        .contains(&"PUT /rest/config/folders/f-1".to_owned()));
    client
        .change(
            "f-1",
            SyncChange {
                pc_path: Some("/tmp/nas-sync-photos".into()),
                ..SyncChange::default()
            },
        )
        .await
        .unwrap();
    assert!(api
        .calls()
        .contains(&"DELETE /rest/config/folders/stale".to_owned()));
    assert!(api
        .calls()
        .contains(&"DELETE /rest/config/devices/OLD".to_owned()));
    assert!(api
        .calls()
        .contains(&"PUT /rest/config/folders/f-1".to_owned()));

    let (last, entries) = client.follow_events(0).await.unwrap();
    assert_eq!(last, 3);
    assert_eq!(client.record(entries).len(), 1);
    assert_eq!(client.history(10)[0].path, "a.jpg");
    assert_eq!(client.history(10)[0].action, "added");
    assert_eq!(
        client.local_folder("f-1").await,
        Ok(PathBuf::from("/tmp/nas-sync-photos"))
    );
    assert_eq!(
        client.local_folder("unknown").await,
        Err(ClientError::InvalidSync)
    );

    assert_eq!(client.folders("").await.unwrap()[0].name, "Dati");
    let taken = NewSync {
        name: "Nested".into(),
        nas_path: "v-1/Other".into(),
        pc_path: "/tmp/nas-sync-photos/inner".into(),
        mode: "two-way".into(),
    };
    assert_eq!(client.create(taken).await, Err(ClientError::FolderTaken));
    let relative = NewSync {
        name: "Relative".into(),
        nas_path: "v-1/Other".into(),
        pc_path: "relative".into(),
        mode: "two-way".into(),
    };
    assert_eq!(client.create(relative).await, Err(ClientError::InvalidSync));

    let computer = Scratch::new("client-computer");
    let inside = NewSync {
        name: "Inside".into(),
        nas_path: "v-1/Docs".into(),
        pc_path: scratch.0.join("Docs").to_string_lossy().into_owned(),
        mode: "nas-to-pc".into(),
    };
    assert_eq!(client.create(inside).await, Err(ClientError::InvalidSync));
    let fresh = NewSync {
        name: "Docs".into(),
        nas_path: "v-1/Docs".into(),
        pc_path: computer.0.join("Docs").to_string_lossy().into_owned(),
        mode: "nas-to-pc".into(),
    };
    client.create(fresh).await.unwrap();
    client
        .change(
            "f-1",
            SyncChange {
                paused: Some(true),
                ..SyncChange::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(client.snapshot().await.syncs[0].state, "paused");
    assert_eq!(
        client.change("unknown", SyncChange::default()).await,
        Err(ClientError::InvalidSync)
    );
    client.remove("f-1").await.unwrap();

    client.set_paused(true).await.unwrap();
    assert_eq!(client.snapshot().await.status, Status::Paused);
    client
        .save_preferences(Preferences {
            notifications: false,
            autostart: false,
            start_minimized: true,
            panel: false,
            max_send_kbps: 64,
            max_recv_kbps: 0,
        })
        .await
        .unwrap();
    client
        .set_appearance(Appearance {
            locale: "en".into(),
            theme: "light".into(),
        })
        .await
        .unwrap();
    assert_eq!(
        client
            .set_appearance(Appearance {
                locale: "xx".into(),
                theme: "light".into()
            })
            .await,
        Err(ClientError::InvalidSync)
    );
    assert_eq!(client.snapshot().await.appearance.theme, "light");
    client.move_link("127.0.0.1", gateway.port).await.unwrap();
    let impostor = nas(OTHER);
    assert_eq!(
        client.move_link("127.0.0.1", impostor.port).await,
        Err(ClientError::NotANas)
    );

    let restarted = Client::new(
        scratch.0.clone(),
        Arc::new(Memory::default()),
        Some(Engine::answering(scratch.0.join("engine"), api.port)),
    );
    assert_eq!(restarted.history(10).len(), 1);
    assert_eq!(restarted.snapshot().await.link.unwrap().name, "Studio PC");
    assert_eq!(
        restarted.inner.lock().await.problem,
        Some(ClientError::NotPaired)
    );

    client.disconnect().await.unwrap();
    assert!(client.snapshot().await.link.is_none());
    assert!(client.history(10).is_empty());
    assert_eq!(client.folders("").await, Err(ClientError::NotPaired));
}

#[tokio::test]
async fn an_unreachable_nas_is_counted_from_its_first_failure() {
    let scratch = Scratch::new("client");
    let gateway = nas(CA);
    let secrets = Arc::new(Memory::default());
    secrets.save(CLIENT_KEY).unwrap();
    let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = closed.local_addr().unwrap().port();
    drop(closed);
    let mut settings = linked();
    if let Some(link) = settings.link.as_mut() {
        link.port = port;
    }
    settings::save(&scratch.0, &settings).unwrap();
    let client = Client::new(scratch.0.clone(), secrets, None);
    client.tick().await;
    assert!(client.unreachable_for().await.is_some());
    let snapshot = client.snapshot().await;
    assert_eq!(snapshot.status, Status::Disconnected);
    assert_eq!(
        client
            .probe("127.0.0.1", gateway.port)
            .await
            .unwrap()
            .fingerprint,
        snapshot.link.unwrap().fingerprint
    );
    assert_eq!(
        client
            .connect("127.0.0.1", gateway.port, "x", "a", "b", "PC")
            .await,
        Err(ClientError::TrustChanged)
    );

    let fingerprint = client
        .probe("127.0.0.1", gateway.port)
        .await
        .unwrap()
        .fingerprint;
    let started = std::time::Instant::now();
    assert_eq!(
        client
            .connect("127.0.0.1", gateway.port, &fingerprint, "a", "b", "PC")
            .await,
        Err(ClientError::EngineUnavailable)
    );
    assert!(started.elapsed() < std::time::Duration::from_secs(5));
    assert!(client.follow_events(0).await.is_err());
    client.engine_started().await;
}

/// An engine whose link to the NAS is up or down, with the last failed attempt.
fn engine_with_link(connected: bool) -> Server {
    http(move |request| match request.path.as_str() {
        "/rest/system/status" => reply(
            200,
            &format!(
                r#"{{"myID":"{PC_ID}","lastDialStatus":{{"tcp://127.0.0.1:9":{{"error":"dial tcp: i/o timeout"}}}}}}"#
            ),
        ),
        "/rest/config/devices" | "/rest/config/folders" => reply(200, "[]"),
        "/rest/system/connections" => reply(
            200,
            &format!(r#"{{"connections":{{"{NAS_ID}":{{"connected":{connected}}}}}}}"#),
        ),
        path if path.starts_with("/rest/db/completion") => reply(
            200,
            r#"{"remoteState":"valid","needBytes":0,"needItems":0,"needDeletes":0}"#,
        ),
        path if path.starts_with("/rest/events") => reply(
            200,
            r#"[{"id":1,"type":"LocalChangeDetected","time":"t","data":{"folder":"f-1","type":"file","action":"added","path":"a.jpg"}}]"#,
        ),
        _ => reply(200, r#"{"state":"idle"}"#),
    })
}

/// A linked client, with the NAS at `host` and its sync port at `sync_port`.
fn linked_client(scratch: &Scratch, host: &str, ports: (u16, u16), engine: u16) -> Client {
    let secrets = Arc::new(Memory::default());
    secrets.save(CLIENT_KEY).unwrap();
    let mut settings = linked();
    settings.chosen = Some([("f-1".to_owned(), "/tmp/nas-sync-photos".to_owned())].into());
    if let Some(link) = settings.link.as_mut() {
        link.host = host.into();
        (link.port, link.sync_port) = ports;
    }
    settings::save(&scratch.0, &settings).unwrap();
    let engine = Engine::answering(scratch.0.join("engine"), engine);
    Client::new(scratch.0.clone(), secrets, Some(engine))
}

fn outcomes(report: &Report) -> Vec<(Step, Outcome)> {
    report
        .checks
        .iter()
        .map(|check| (check.step, check.outcome))
        .collect()
}

#[tokio::test]
async fn the_engine_is_given_the_address_and_not_the_name_of_the_nas() {
    let (gateway, api) = (nas(CA), engine_with_link(true));
    let scratch = Scratch::new("client-name");
    let client = linked_client(&scratch, "localhost", (gateway.port, 9), api.port);
    client.refresh().await;
    let seen = api.seen.lock().unwrap().clone();
    let device = seen
        .iter()
        .find(|request| request.path == format!("/rest/config/devices/{NAS_ID}"))
        .unwrap();
    assert!(device.body.contains("tcp://"));
    assert!(!device.body.contains("localhost"));

    client.refresh().await;
    let given = |calls: Vec<String>| {
        calls
            .iter()
            .filter(|call| call.starts_with("PUT /rest/config/devices"))
            .count()
    };
    assert_eq!(given(api.calls()), 1);
}

#[tokio::test]
async fn a_closed_sync_port_is_named_and_its_changes_wait() {
    let (gateway, api) = (nas(CA), engine_with_link(false));
    let scratch = Scratch::new("client-port");
    let client = linked_client(&scratch, "127.0.0.1", (gateway.port, 9), api.port);
    client.tick().await;
    let (_, entries) = client.follow_events(0).await.unwrap();
    client.record(entries);
    client.tick().await;
    let snapshot = client.snapshot().await;
    assert_eq!(
        (snapshot.status, snapshot.problem),
        (Status::Connecting, None)
    );
    assert_eq!(snapshot.syncs[0].state, "connecting");
    client.inner.lock().await.disconnected_since = Instant::now().checked_sub(CONNECT_WAIT);
    client.tick().await;
    let snapshot = client.snapshot().await;
    assert_eq!(snapshot.status, Status::Disconnected);
    assert_eq!(snapshot.syncs[0].state, "offline");
    assert_eq!(snapshot.problem, Some(ClientError::SyncPortUnreachable));
    assert!(!client.history(1)[0].sent);

    let report = client.check().await.unwrap();
    assert!(report.active);
    assert_eq!(
        outcomes(&report),
        [
            (Step::Address, Outcome::Passed),
            (Step::Gateway, Outcome::Passed),
            (Step::Pairing, Outcome::Passed),
            (Step::Engine, Outcome::Passed),
            (Step::Port, Outcome::Failed),
            (Step::Link, Outcome::Skipped),
        ]
    );
    let log = std::fs::read_to_string(&report.log).unwrap();
    assert!(log.contains("state: Disconnected, SyncPortUnreachable, dial tcp: i/o timeout"));
    assert!(log.contains("check Port: Failed"));

    client.set_paused(true).await.unwrap();
    let paused = client.check().await.unwrap();
    assert!(!paused.active);
    assert_eq!(paused.checks[4].outcome, Outcome::Skipped);
}

#[tokio::test]
async fn a_link_that_works_passes_every_step_and_confirms_the_changes() {
    let (gateway, api) = (nas(CA), engine_with_link(true));
    let open = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let sync_port = open.local_addr().unwrap().port();
    let scratch = Scratch::new("client-check");
    let client = linked_client(&scratch, "127.0.0.1", (gateway.port, sync_port), api.port);
    client.tick().await;
    let (_, entries) = client.follow_events(0).await.unwrap();
    client.record(entries);
    let report = client.check().await.unwrap();
    assert!(report
        .checks
        .iter()
        .all(|check| check.outcome == Outcome::Passed));
    assert!(client.history(1)[0].sent);
}

#[tokio::test]
async fn a_failed_step_skips_the_ones_that_need_it() {
    let open = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let sync_port = open.local_addr().unwrap().port();
    let (gateway, api) = (nas(CA), engine_with_link(false));
    let scratch = Scratch::new("client-step");
    let client = linked_client(&scratch, "127.0.0.1", (gateway.port, sync_port), api.port);
    let report = client.check().await.unwrap();
    assert_eq!(report.checks[5].error, Some(ClientError::NotConnected));

    let unknown = linked_client(&scratch, "", (gateway.port, sync_port), api.port);
    let report = unknown.check().await.unwrap();
    assert_eq!(report.checks[0].error, Some(ClientError::NasUnreachable));
    assert!(report.checks[1..3]
        .iter()
        .all(|check| check.outcome == Outcome::Skipped));

    let closed = linked_client(&scratch, "127.0.0.1", (9, sync_port), api.port);
    let report = closed.check().await.unwrap();
    assert_eq!(report.checks[1].outcome, Outcome::Failed);
    assert_eq!(report.checks[2].outcome, Outcome::Skipped);

    let unlinked = Scratch::new("client-unlinked");
    let client = Client::new(unlinked.0.clone(), Arc::new(Memory::default()), None);
    assert_eq!(client.check().await, Err(ClientError::NotPaired));
}

#[tokio::test]
async fn a_folder_that_only_receives_keeps_its_own_changes_out_of_the_history() {
    let api = engine_with_link(true);
    let scratch = Scratch::new("client-receive");
    let client = linked_client(&scratch, "127.0.0.1", (9, 9), api.port);
    client.inner.lock().await.syncs = vec![RemoteSync {
        mode: "nas-to-pc".into(),
        ..remote("f-1", "synced")
    }];
    let (last, entries) = client.follow_events(0).await.unwrap();
    assert_eq!(last, 1);
    assert!(entries.is_empty());
}

/// A keyring that answers nothing, like one the desktop could not open.
struct Broken;

impl Secrets for Broken {
    fn save(&self, _: &str) -> Result<(), ClientError> {
        Err(ClientError::SecretUnavailable)
    }

    fn load(&self) -> Result<Option<String>, ClientError> {
        Err(ClientError::SecretUnavailable)
    }

    fn forget(&self) -> Result<(), ClientError> {
        Err(ClientError::SecretUnavailable)
    }
}

#[tokio::test]
async fn a_broken_keyring_is_named_and_does_not_keep_the_nas_linked() {
    let scratch = Scratch::new("client");
    let settings = Settings {
        link: Some(Link {
            name: "Studio PC".into(),
            host: "127.0.0.1".into(),
            port: 443,
            authority: CA.into(),
            certificate: String::new(),
            nas_id: NAS_ID.into(),
            sync_port: 22000,
        }),
        ..Settings::default()
    };
    settings::save(&scratch.0, &settings).unwrap();
    let client = Client::new(scratch.0.clone(), Arc::new(Broken), None);
    assert_eq!(
        client.inner.lock().await.problem,
        Some(ClientError::SecretUnavailable)
    );

    client.disconnect().await.unwrap();
    assert_eq!(client.snapshot().await.status, Status::Unconfigured);
    assert!(settings::load(&scratch.0).unwrap().link.is_none());
    let log = std::fs::read_to_string(scratch.0.join("client.log")).unwrap();
    assert!(log.contains("saved link not opened") && log.contains("key not removed"));
}

#[tokio::test]
async fn the_files_found_by_a_new_sync_are_added_and_lost_events_are_made_up_for() {
    let gateway = nas(CA);
    let api = http(|request| match request.path.as_str() {
        "/rest/system/status" => reply(200, &format!(r#"{{"myID":"{PC_ID}"}}"#)),
        "/rest/config/devices" | "/rest/config/folders" => reply(200, "[]"),
        "/rest/db/browse?folder=f-1" => reply(
            200,
            r#"[{"name":"2026","type":"FILE_INFO_TYPE_DIRECTORY","children":[{"name":"lost.jpg","type":"FILE_INFO_TYPE_FILE"}]}]"#,
        ),
        path if path.starts_with("/rest/events") => {
            let event = |id: u32, path: &str| {
                format!(
                    r#"{{"id":{id},"type":"LocalChangeDetected","time":"t","data":{{"folder":"f-1","type":"file","action":"modified","path":"{path}"}}}}"#
                )
            };
            let events = if path.contains("since=0&") {
                [event(1, "a.jpg"), event(2, "a.jpg")].join(",")
            } else if path.contains("since=2&") {
                event(9, "b.jpg")
            } else {
                event(10, "2026/lost.jpg")
            };
            reply(200, &format!("[{events}]"))
        }
        _ => reply(200, ""),
    });
    let scratch = Scratch::new("client-added");
    let computer = Scratch::new("client-added-computer");
    let client = linked_client(&scratch, "127.0.0.1", (gateway.port, 9), api.port);
    client
        .create(NewSync {
            name: "Photos".into(),
            nas_path: "v-1/Photos".into(),
            pc_path: computer.0.to_string_lossy().into_owned(),
            mode: "two-way".into(),
        })
        .await
        .unwrap();
    let mut since = 0;
    let mut actions = Vec::new();
    for _ in 0..3 {
        let (last, entries) = client.follow_events(since).await.unwrap();
        since = last;
        actions.extend(entries.into_iter().map(|entry| (entry.path, entry.action)));
    }
    let expected = [
        ("a.jpg", "added"),
        ("a.jpg", "modified"),
        ("b.jpg", "added"),
        ("2026/lost.jpg", "modified"),
    ];
    assert_eq!(
        actions,
        expected.map(|(path, action)| (path.to_owned(), action.to_owned()))
    );
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn the_folders_in_sync_are_known_once_the_nas_has_named_them() {
    let scratch = Scratch::new("client-marked");
    let client = Client::new(scratch.0.clone(), Arc::new(Memory::default()), None);
    assert_eq!(client.synced_folders().await, Some(Vec::new()));

    {
        let mut inner = client.inner.lock().await;
        inner.settings = linked();
        inner.settings.chosen = Some(BTreeMap::from([
            ("a".into(), "/home/me/Photos".into()),
            ("b".into(), "/home/me/Photos".into()),
            ("c".into(), "/home/me/Other".into()),
        ]));
        let mut paused = remote("a", "paused");
        paused.paused = true;
        let mut revoked = remote("b", "revoked");
        revoked.revoked = true;
        inner.syncs = vec![paused, revoked, remote("c", "synced")];
    }
    assert_eq!(client.synced_folders().await, None);

    client.inner.lock().await.refreshed = Some(Instant::now());
    let photos = Some(vec![PathBuf::from("/home/me/Photos")]);
    assert_eq!(client.synced_folders().await, photos);

    client.inner.lock().await.problem = Some(ClientError::NasUnreachable);
    assert_eq!(client.synced_folders().await, None);
}
