//! 真实会话的机器窗口查询：没有工厂的服务端答“没有机器”，越权坐标被拒，两条通道都走得通。

use mw_net::{Mode, NetSession, RemoteConfig, SessionEvent, Trust};
use mw_network::{
    authority::{hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService},
    identity::Identity,
    Server,
};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_world::{BlockDef, Chunk, ChunkPos, LocalPos, Registry};
use std::{
    fmt::Write,
    sync::Arc,
    time::{Duration, Instant},
};

fn wait_for(what: &str, mut check: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(15);
    while !check() {
        assert!(Instant::now() < deadline, "等待超时：{what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn session_machine_query_reports_no_machine_and_refuses_out_of_grant() {
    let home = tempfile::tempdir().unwrap();
    let root = home.path();
    let mut registry = Registry::new();
    let stone = registry.register(BlockDef::solid("base:stone", 1)).unwrap();
    let mut store = DirStore::create(root.join("save"), &registry, WorldMeta::default()).unwrap();
    // 脚下有实心方块的出生点，入场才会成功。
    let mut chunk = Chunk::default();
    chunk.set(LocalPos::new(2, 1, 3), stone);
    store.put(ChunkPos::new(0, 0, 0), &chunk);
    store.flush().unwrap();
    drop(store);
    let mut key = String::new();
    for byte in hash_ticket(&[7; 32]) {
        write!(key, "{byte:02x}").unwrap();
    }
    std::fs::write(
        root.join("access"),
        format!("revision 1\n{key} 7 1 0 0 0\n"),
    )
    .unwrap();
    let (_, grants) = AuthorityGrants::from_access_file(&root.join("access")).unwrap();
    let auth = AuthorityService::open(AuthorityConfig::new(root.join("save"), grants)).unwrap();
    let id = Identity::load_or_create(&root.join("id")).unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    let server = rt
        .block_on(Server::bind(
            "127.0.0.1:0".parse().unwrap(),
            Mode::Auto,
            &id,
        ))
        .unwrap()
        .with_authority(auth);
    let addr = server.local_addr();
    let task = rt.spawn(server.run());
    let registry = Arc::new(registry);
    for mode in [Mode::Quic, Mode::Tcp] {
        let session = NetSession::connect(
            RemoteConfig {
                expected_packs: mw_net::PackRequirements::empty(mw_net::ENGINE_VERSION),
                appearance_pack: None,
                addr,
                mode,
                ticket: [7; 32],
                trust: Trust::Pinned(id.fingerprint()),
            },
            registry.clone(),
        );
        for pos in [[5, 1, 0], [-1, 1, 0]] {
            session.query_machine(pos);
        }
        let (mut none, mut refused) = (None, false);
        wait_for("两条机器查询的结果", || {
            for event in session.poll_events() {
                match event {
                    SessionEvent::MachineContents {
                        pos,
                        revision,
                        data,
                    } => {
                        assert_eq!(pos, [5, 1, 0]);
                        none = Some((revision, data))
                    }
                    SessionEvent::MachineQueryFailed { pos, .. } => {
                        assert_eq!(pos, [-1, 1, 0], "越权坐标被拒");
                        refused = true;
                    }
                    _ => {}
                }
            }
            none.is_some() && refused
        });
        assert_eq!(none, Some((0, None)), "{mode:?}");
        session.disconnect();
    }
    task.abort();
}
