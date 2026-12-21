//! 真实会话的容器内容查询：内容字节与手推的 `chests` v4 编码一致，无容器与越权各有明确事件。

use mw_net::{Mode, NetSession, RemoteConfig, SessionEvent, Trust};
use mw_network::{
    authority::{hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService},
    identity::Identity,
    Server,
};
use mw_save::{ChunkStore, DirStore, StateStore, WorldMeta};
use mw_world::{BlockDef, Chunk, ChunkPos, LocalPos, Registry};
use std::{
    fmt::Write,
    sync::Arc,
    time::{Duration, Instant},
};

const CHEST: [i32; 3] = [4, 1, 0];

/// 只含一个箱子的 v4 域：版本 4、记录数 1、坐标、格数 2、每格容量覆盖值 0（没有）；
/// 格 0 为 8 个 `cobble`，格 1 为空。
fn expected_v4() -> Vec<u8> {
    let mut out = vec![4];
    out.extend(1u32.to_le_bytes());
    for v in CHEST {
        out.extend(v.to_le_bytes());
    }
    out.extend(2u32.to_le_bytes());
    out.extend(0u32.to_le_bytes());
    let key = b"cobble";
    out.extend((key.len() as u16).to_le_bytes());
    out.extend(key);
    out.extend(8u32.to_le_bytes());
    out.extend(0u32.to_le_bytes());
    out.extend(0u16.to_le_bytes());
    out
}

fn wait_for(what: &str, mut check: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(15);
    while !check() {
        assert!(Instant::now() < deadline, "等待超时：{what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn session_query_returns_contents_empties_and_refusals() {
    let home = tempfile::tempdir().unwrap();
    let root = home.path();
    let mut registry = Registry::new();
    let stone = registry.register(BlockDef::solid("base:stone", 1)).unwrap();
    let mut store = DirStore::create(root.join("save"), &registry, WorldMeta::default()).unwrap();
    // 脚下有实心方块的出生点，入场才会成功。
    let mut chunk = Chunk::default();
    chunk.set(LocalPos::new(2, 1, 3), stone);
    store.put(ChunkPos::new(0, 0, 0), &chunk);
    store.write_state("chests", &expected_v4()).unwrap();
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
        for pos in [CHEST, [5, 1, 0], [-1, 1, 0]] {
            session.query_chest(pos);
        }
        let (mut full, mut empty, mut refused) = (None, None, false);
        wait_for("三条容器查询的结果", || {
            for event in session.poll_events() {
                match event {
                    SessionEvent::ChestContents {
                        pos,
                        revision,
                        data,
                    } if pos == CHEST => full = Some((revision, data)),
                    SessionEvent::ChestContents {
                        pos,
                        revision,
                        data,
                    } => {
                        assert_eq!(pos, [5, 1, 0]);
                        empty = Some((revision, data))
                    }
                    SessionEvent::ChestQueryFailed { pos, .. } => {
                        assert_eq!(pos, [-1, 1, 0], "越权坐标被拒");
                        refused = true;
                    }
                    _ => {}
                }
            }
            full.is_some() && empty.is_some() && refused
        });
        assert_eq!(full, Some((0, Some(expected_v4()))), "{mode:?}");
        assert_eq!(empty, Some((0, None)), "{mode:?}");
        session.disconnect();
    }
    task.abort();
}
