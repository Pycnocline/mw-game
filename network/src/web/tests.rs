use super::*;
use mw_world::{BlockDef, BlockId, LocalPos};

fn world() -> (BTreeMap<ChunkPos, Chunk>, Vec<String>) {
    let mut c = Chunk::default();
    c.set(LocalPos::new(1, 0, 1), BlockId(1));
    (
        BTreeMap::from([(ChunkPos::new(0, 0, 0), c)]),
        vec!["base:air".into(), "base:stone".into()],
    )
}

#[test]
fn feed_publishes_columns_and_explores_around_players() {
    let dir = tempfile::tempdir().unwrap();
    let setup = WebSetup::new("127.0.0.1:0".parse().unwrap(), false, dir.path()).unwrap();
    let shared = Shared::open(&setup).unwrap();
    let (chunks, names) = world();
    let mut feed = Feed::new(shared.clone(), &names, None);
    feed.tick(&chunks, &[(PlayerId(3), [8.0, 1.0, 8.0])]);
    assert!(shared.map().columns.column(1, 1).is_some());
    assert!(shared.map().fog.team(3).is_explored(0, 0));
    assert!(shared.map().fog.team(3).is_explored(-4, 4));
    assert!(!shared.map().fog.team(3).is_explored(5, 0));
    assert!(!shared.map().fog.team(4).is_explored(0, 0));
    drop(feed);
    drop(shared);
    assert!(dir.path().join("web/fog.bin").exists());
    assert!(dir.path().join("web/columns.bin").exists());
    let _ = BlockDef::solid("x", 0);
}

#[test]
fn a_paired_browser_command_reaches_the_authority_queue_and_gets_its_reply() {
    use std::io::{Read, Write};
    use std::net::TcpStream;
    let dir = tempfile::tempdir().unwrap();
    let setup = WebSetup::new("127.0.0.1:0".parse().unwrap(), false, dir.path()).unwrap();
    let shared = Shared::open(&setup).unwrap();
    shared.resume(&[]);
    let addr = shared.addr();
    let post = move |path: &str, token: Option<&str>, body: &str| {
        let auth = token.map_or(String::new(), |t| format!("Authorization: Bearer {t}\r\n"));
        let mut s = TcpStream::connect(addr).unwrap();
        write!(
            s,
            "POST {path} HTTP/1.1\r\nHost: x\r\n{auth}Content-Length: {}\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).unwrap();
        let (head, body) = out.split_once("\r\n\r\n").unwrap();
        (head.lines().next().unwrap().to_owned(), body.to_owned())
    };
    let code = shared.issue_code(7).unwrap();
    let (_, paired) = post("/api/pair", None, &format!(r#"{{"code":"{code}"}}"#));
    let paired: serde_json::Value = serde_json::from_str(&paired).unwrap();
    let token = paired["token"].as_str().unwrap().to_owned();
    // 权威线程的替身：每隔一会儿取队列，记下谁下的什么，并回执。
    let ops = shared.ops().clone();
    let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
    let log = seen.clone();
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let flag = stop.clone();
    let authority = std::thread::spawn(move || {
        while !flag.load(std::sync::atomic::Ordering::Relaxed) {
            for job in ops.take() {
                let item = match &job.action {
                    Action::Op(o) => o.item.clone(),
                    Action::Target { item, .. } => item.clone(),
                    Action::Vault { op, .. } => format!("{op:?}"),
                };
                log.lock().unwrap().push((job.player, item));
                let _ = job.reply.send(Ok(serde_json::json!({"done": true})));
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    });
    let cmd = r#"{"account":7,"device":1,"op":1,"scope":{"team":7,"base":1},"expect":null,"cmd":{"type":"PlaceOrder","recipe":"copper_dust","qty":4,"deadline_ms":null,"desk":[2,1,3]}}"#;
    let (status, body) = post("/api/command", Some(&token), cmd);
    assert!(status.contains("200"), "{status} {body}");
    assert!(body.contains(r#""done":true"#));
    // 发给别人的队伍、带非法物品键都不会进队列。
    let other_team = cmd
        .replace(r#""team":7"#, r#""team":8"#)
        .replace(r#""op":1"#, r#""op":3"#);
    assert!(post("/api/command", Some(&token), &other_team)
        .0
        .contains("403"));
    let bad = cmd
        .replace("copper_dust", "a:b")
        .replace(r#""op":1"#, r#""op":2"#);
    assert!(post("/api/command", Some(&token), &bad)
        .1
        .contains("bad_item"));
    stop.store(true, std::sync::atomic::Ordering::Relaxed);
    authority.join().unwrap();
    assert_eq!(
        *seen.lock().unwrap(),
        [(7, "route:order:copper_dust:4".to_owned())]
    );
}

#[test]
fn each_account_reads_only_its_own_waypoints_and_only_after_a_change() {
    let dir = tempfile::tempdir().unwrap();
    let setup = WebSetup::new("127.0.0.1:0".parse().unwrap(), false, dir.path()).unwrap();
    let shared = Shared::open(&setup).unwrap();
    let mut feed = Feed::new(shared.clone(), &[], None);
    let marks = |name: &str| BTreeMap::from([(3, vec![(name.to_owned(), 1, 2)])]);
    feed.marks(0, || marks("家"));
    feed.marks(0, || panic!("unchanged revision is not read again"));
    let layer = |account| {
        use mw_console_gateway::MapProvider;
        shared
            .map()
            .layer(account, "overworld", "waypoints")
            .unwrap()
    };
    assert_eq!(
        layer(3),
        serde_json::json!([{"x": 1, "z": 2, "name": "家"}])
    );
    assert_eq!(layer(4), serde_json::json!([]));
    feed.marks(1, || marks("矿"));
    assert_eq!(layer(3)[0]["name"], "矿");
}

#[test]
fn web_claims_layer_shows_own_team_and_public_claims_only() {
    use mw_console_gateway::MapProvider;
    let dir = tempfile::tempdir().unwrap();
    let setup = WebSetup::new("127.0.0.1:0".parse().unwrap(), false, dir.path()).unwrap();
    let shared = Shared::open(&setup).unwrap();
    let mut feed = Feed::new(shared.clone(), &[], None);
    let view = |public| ClaimView {
        teams: BTreeMap::from([(1, 10), (2, 10), (3, 20)]),
        areas: vec![(
            10,
            public,
            ClaimArea {
                x: -16,
                z: 32,
                w: 16,
                h: 16,
                name: "北岸".into(),
            },
        )],
    };
    feed.claims(1, || view(false));
    feed.claims(1, || panic!("unchanged revision is not read again"));
    let layer = |account| shared.map().layer(account, "overworld", "claims").unwrap();
    let expected = serde_json::json!([{"x": -16, "z": 32, "w": 16, "h": 16, "name": "北岸"}]);
    assert_eq!(layer(1), expected);
    assert_eq!(layer(2), expected, "teammate sees own team claim");
    assert_eq!(layer(3), serde_json::json!([]), "other team hides private");
    assert_eq!(layer(9), serde_json::json!([]), "stranger hides private");

    feed.claims(2, || view(true));
    assert_eq!(layer(3), expected, "public claim is visible");

    feed.claims(3, ClaimView::default);
    assert_eq!(layer(1), serde_json::json!([]));
    assert_eq!(layer(3), serde_json::json!([]));
}
