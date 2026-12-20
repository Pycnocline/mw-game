//! 死亡链路测试共用：开服、模拟崩溃、读盘辅助。
use anyhow::Result;
use mw_network::{
    authority::{AuthorityConfig, AuthorityGrants, AuthorityService, LiveClient},
    identity::Identity,
    trust::Trust,
    Mode, Server,
};
use mw_save::{DirStore, StateStore};
use std::path::Path;
use std::sync::Arc;

pub struct Up {
    pub auth: Arc<AuthorityService>,
    pub client: LiveClient,
    pub handle: tokio::task::JoinHandle<()>,
}

pub async fn start(
    dir: &Path,
    id: &Identity,
    grants: AuthorityGrants,
    ticket: [u8; 32],
) -> Result<Up> {
    let auth = AuthorityService::open(AuthorityConfig::new(dir, grants))?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, id)
        .await?
        .with_authority(auth.clone());
    let client = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), ticket);
    let handle = tokio::spawn(async move {
        let _ = server.run().await;
    });
    Ok(Up {
        auth,
        client,
        handle,
    })
}

/// 模拟崩溃：不做边界存档，直接丢掉服务，等模拟线程退出释放日志。
pub async fn crash(up: Up) {
    up.handle.abort();
    drop(up.client);
    drop(up.auth);
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
}

/// 读盘上某个状态域的原始字节。
pub fn state(dir: &Path, blocks: &mw_world::Registry, domain: &str) -> Result<Option<Vec<u8>>> {
    let mut store = DirStore::open_readonly(dir, blocks)?;
    Ok(store.read_state(domain)?)
}

/// 背包里某物品的总件数（主背包加收纳包），取自服务端权威背包。
pub async fn held(client: &LiveClient, item: &str) -> Result<u32> {
    let (_, snap) = client.fetch_inventory(Mode::Tcp).await?;
    let reg = mw_sandbox::builtin()
        .map_err(|e| anyhow::anyhow!("{e:?}"))?
        .0;
    let inv = mw_player_store::decode_inv(&reg, &snap.data)?;
    let id = reg.id(item).ok_or_else(|| anyhow::anyhow!("item {item}"))?;
    Ok(inv
        .inv
        .slots()
        .iter()
        .chain(inv.pack.slots())
        .flatten()
        .filter(|s| s.item == id)
        .map(|s| s.count)
        .sum())
}

use mw_mod_drops::{DropsModule, DROPS_ID};
use mw_runtime::{ModuleSet, RawCmd, WorldConfig};
use mw_save::{ChunkStore, WorldMeta};
use mw_world::{BlockDef, BlockRegistry, Chunk, ChunkPos, LocalPos, Registry};

/// 两个相邻区块的平地：`(0,0,0)` 与 `(1,0,0)` 的 y=0 层全是石头，其上是空气。
/// `chest` 为假时不登记箱子方块（遗物无处可放，只能散落）。
pub fn flat_world(dir: &Path, chest: bool) -> Result<Registry> {
    let mut blocks = Registry::new();
    // 区域区块按需加载时生成器要用到整套标准方块，所以登记完整调色板。
    mw_worldgen::Palette::register(&mut blocks).unwrap();
    let stone = blocks.lookup("base:stone").unwrap();
    if chest {
        blocks.register(BlockDef::solid("base:chest", 1)).unwrap();
    }
    let meta = WorldMeta {
        spawn: Some([0, 0, 0]),
        records: [(
            "items.names".into(),
            "base:copper_ore,base:iron_ore,base:cobble,base:stone".into(),
        )]
        .into(),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    store.begin_batch();
    let mut floor = Chunk::default();
    for x in 0..16 {
        for z in 0..16 {
            floor.set(LocalPos::new(x, 0, z), stone);
        }
    }
    for pos in [ChunkPos::new(0, 0, 0), ChunkPos::new(1, 0, 0)] {
        store.put(pos, &floor);
    }
    let mut modules = ModuleSet::new();
    modules.add(DropsModule);
    let mut world = modules.build(WorldConfig::default()).unwrap();
    world
        .submit(RawCmd {
            target: DROPS_ID.into(),
            player: 1,
            op: 1,
            expected_revision: 0,
            payload: b"spawn 1000 8000 3000 8000 0 0 1 5 0".to_vec(),
        })
        .unwrap();
    world.save(&mut store).unwrap();
    store.flush()?;
    Ok(blocks)
}

/// 玩家 7 的授权：出生在 `(0,0,0)`，`(1,0,0)` 只读（不可编辑）。命令权限含 give 与 tp。
pub fn flat_grants(ticket: [u8; 32], dir: &Path) -> Result<AuthorityGrants> {
    use std::fmt::Write as _;
    let mut access = String::from("revision 1\nallow 7 give,tp\nregion 7 read 1 0 0 1 0 0\n");
    for b in mw_network::authority::hash_ticket(&ticket) {
        write!(access, "{b:02x}")?;
    }
    writeln!(access, " 7 1 0 0 0")?;
    let path = dir.join("access");
    std::fs::write(&path, access)?;
    let grants = AuthorityGrants::from_access_file(&path)?.1;
    // 区域区块只在主机记录的视距中心附近可见。
    grants.track_position(mw_session::PlayerId(7), [0.5, 1.0, 0.5]);
    Ok(grants)
}

/// 建立在线位姿并传送到 `feet`（须有 tp 权限）。
pub async fn stand_at(client: &LiveClient, op: u64, feet: [f32; 3]) -> Result<()> {
    use mw_network::authority::PlayerMove;
    let (_, open) = client
        .update_presence(Mode::Quic, PlayerMove::default())
        .await?;
    client
        .update_presence(
            Mode::Quic,
            PlayerMove {
                lease: open.lease,
                sequence: 1,
                pose: Some(open.pose),
            },
        )
        .await?;
    client
        .prepare_chunk(Mode::Tcp, ChunkPos::new(1, 0, 0))
        .await?;
    let line = format!("/tp {} {} {}", feet[0], feet[1], feet[2]);
    client
        .submit_server_command(Mode::Tcp, mw_session::OpId(op), &line)
        .await?;
    Ok(())
}
