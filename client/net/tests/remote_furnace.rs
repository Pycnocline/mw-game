//! 真实会话的熔炉内容查询：服务端存档里的熔炉经 `query_chest` 原样回到客户端，是手推的 `furnaces` v2 编码。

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

const FURNACE: [i32; 3] = [4, 1, 0];

/// 只含一座熔炉的 v2 域：记录数 1、坐标、四个时钟（燃料剩余 20 秒、初始 32 秒、进度 1 秒、总耗时 4 秒）、
/// 配方名 `smelt_iron`、四格（格 0 为 2 个 `iron_ore`，其余为空）。
fn expected_v2() -> Vec<u8> {
    let mut out = vec![2];
    out.extend(1u32.to_le_bytes());
    for v in FURNACE {
        out.extend(v.to_le_bytes());
    }
    for t in [20_000u64, 32_000, 1_000, 4_000] {
        out.extend(t.to_le_bytes());
    }
    let recipe = b"smelt_iron";
    out.extend((recipe.len() as u16).to_le_bytes());
    out.extend(recipe);
    let key = b"iron_ore";
    out.extend((key.len() as u16).to_le_bytes());
    out.extend(key);
    out.extend(2u32.to_le_bytes());
    out.extend(0u32.to_le_bytes());
    for _ in 0..3 {
        out.extend(0u16.to_le_bytes());
    }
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
fn session_query_returns_a_furnace_with_its_burn_state() {
    let home = tempfile::tempdir().unwrap();
    let root = home.path();
    let mut registry = Registry::new();
    let stone = registry.register(BlockDef::solid("base:stone", 1)).unwrap();
    let mut store = DirStore::create(root.join("save"), &registry, WorldMeta::default()).unwrap();
    // 脚下有实心方块的出生点，入场才会成功。
    let mut chunk = Chunk::default();
    chunk.set(LocalPos::new(2, 1, 3), stone);
    store.put(ChunkPos::new(0, 0, 0), &chunk);
    store.write_state("furnaces", &expected_v2()).unwrap();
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
        session.query_chest(FURNACE);
        let mut got = None;
        wait_for("熔炉查询的结果", || {
            for event in session.poll_events() {
                if let SessionEvent::ChestContents {
                    pos,
                    revision,
                    data,
                } = event
                {
                    assert_eq!(pos, FURNACE);
                    got = Some((revision, data));
                }
            }
            got.is_some()
        });
        assert_eq!(got, Some((0, Some(expected_v2()))), "{mode:?}");
        session.disconnect();
    }
    task.abort();
}
