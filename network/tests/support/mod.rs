//! 实时权威服务端测试共用的存档与授权表。
use anyhow::Result;
use mw_mod_drops::{DropsModule, DROPS_ID};
use mw_network::authority::{hash_ticket, AuthorityGrants, CommandPerm, LiveClient};
use mw_runtime::{ModuleSet, RawCmd, WorldConfig};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::{OpId, PlayerId};
use mw_world::{BlockDef, BlockId, Chunk, ChunkPos, LocalPos, Registry};
use std::path::Path;

#[allow(dead_code)]
pub mod chests;
#[allow(dead_code)]
pub mod combat;
#[allow(dead_code)]
pub mod craft;
#[allow(dead_code)]
pub mod death;
#[allow(dead_code)]
pub mod life;

pub const TICKET: [u8; 32] = [73; 32];
pub const POS: ChunkPos = ChunkPos::new(0, 0, 0);

pub fn create_save(dir: &Path) -> Result<Registry> {
    let mut blocks = Registry::new();
    blocks.register(BlockDef::solid("base:stone", 1)).unwrap();
    blocks.register(BlockDef::solid("base:sand", 1)).unwrap();
    let meta = WorldMeta {
        records: [(
            "items.names".into(),
            "base:copper,base:iron,base:wood".into(),
        )]
        .into(),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create(dir, &blocks, meta)?;
    let mut chunk = Chunk::default();
    chunk.set(LocalPos::new(0, 0, 0), BlockId(2));
    store.put(POS, &chunk);
    store.flush()?;

    let mut modules = ModuleSet::new();
    modules.add(DropsModule);
    let mut world = modules.build(WorldConfig::default()).unwrap();
    world
        .submit(RawCmd {
            target: DROPS_ID.into(),
            player: 1,
            op: 1,
            expected_revision: 0,
            payload: b"spawn 1000 2000 3000 0 0 0 1 5 0".to_vec(),
        })
        .unwrap();
    world.save(&mut store).unwrap();
    Ok(blocks)
}

pub fn make_grants() -> Result<AuthorityGrants> {
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&TICKET), PlayerId(7), 3, POS)?;
    // 放置现在要消耗背包物品，测试经 /give 备料。
    grants.grant_commands(PlayerId(7), [CommandPerm::Give]);
    Ok(grants)
}

/// 带额外维度记录的分代存档，供维度协议与读盘校验测试使用。
#[allow(dead_code)]
pub fn create_dimension_save(dir: &Path, extra: &[(&str, &str)]) -> Result<Registry> {
    let mut blocks = Registry::new();
    blocks.register(BlockDef::solid("base:stone", 1)).unwrap();
    blocks.register(BlockDef::solid("base:sand", 1)).unwrap();
    let mut records = std::collections::BTreeMap::from([(
        "items.names".to_string(),
        "base:copper,base:iron,base:wood".to_string(),
    )]);
    for (k, v) in extra {
        records.insert((*k).into(), (*v).into());
    }
    let meta = WorldMeta {
        records,
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    let mut chunk = Chunk::default();
    chunk.set(LocalPos::new(0, 0, 0), BlockId(2));
    store.begin_batch();
    store.put(POS, &chunk);
    let mut modules = ModuleSet::new();
    modules.add(DropsModule);
    let world = modules.build(WorldConfig::default()).unwrap();
    world.save(&mut store).unwrap();
    store.flush()?;
    Ok(blocks)
}

/// 一个合法的额外维度：深层探险维度，版本与预设齐全。
#[allow(dead_code)]
pub const DEEP_RECORDS: [(&str, &str); 4] = [
    ("dimensions", "expedition:deep"),
    ("dim.expedition-deep.generator.version", "1"),
    ("dim.expedition-deep.generator.preset", "standard"),
    ("dim.expedition-deep.spawn", "0 70 0"),
];

/// 读出玩家分片里某物品的总件数。
#[allow(dead_code)]
pub fn stored_count(
    dir: &std::path::Path,
    blocks: &mw_world::Registry,
    player: u64,
    item: &str,
) -> anyhow::Result<u32> {
    use mw_player_store::{LocalPlayers, PlayerStore};
    let (reg, _) = mw_sandbox::builtin().map_err(|e| anyhow::anyhow!("{e:?}"))?;
    let mut store = mw_save::DirStore::open_readonly(dir, blocks)?;
    let local = LocalPlayers::open(&mut store, &reg).map_err(|e| anyhow::anyhow!("{e}"))?;
    let state = local
        .load(mw_session::PlayerId(player))
        .map_err(|e| anyhow::anyhow!("{e}"))?
        .ok_or_else(|| anyhow::anyhow!("no shard"))?;
    let id = reg
        .id(item.trim_start_matches("base:"))
        .ok_or_else(|| anyhow::anyhow!("item"))?;
    Ok(state
        .survival
        .inv
        .slots()
        .iter()
        .chain(state.survival.pack.slots())
        .flatten()
        .filter(|s| s.item == id)
        .map(|s| s.count)
        .sum())
}

/// 读出玩家分片里生存背包选中的快捷栏格。
#[allow(dead_code)]
pub fn stored_selected(dir: &Path, blocks: &Registry, player: u64) -> anyhow::Result<usize> {
    use mw_player_store::{LocalPlayers, PlayerStore};
    let (reg, _) = mw_sandbox::builtin().map_err(|e| anyhow::anyhow!("{e:?}"))?;
    let mut store = mw_save::DirStore::open_readonly(dir, blocks)?;
    let local = LocalPlayers::open(&mut store, &reg).map_err(|e| anyhow::anyhow!("{e}"))?;
    let state = local
        .load(PlayerId(player))
        .map_err(|e| anyhow::anyhow!("{e}"))?
        .ok_or_else(|| anyhow::anyhow!("no shard"))?;
    Ok(state.survival.selected)
}

/// 经服务端斜杠命令给发令玩家发物品。`op` 在管理命令回执表里唯一即可。
#[allow(dead_code)]
pub async fn give(client: &LiveClient, op: u64, item: &str, count: u32) -> Result<()> {
    client
        .submit_server_command(
            mw_network::Mode::Tcp,
            OpId(op),
            &format!("/give {item} {count}"),
        )
        .await?;
    Ok(())
}

/// 同步版 [`give`]，供以子进程起服务的测试使用。`pin` 是启动行里的服务端指纹。
#[allow(dead_code)]
pub fn give_blocking(
    addr: &str,
    pin: &str,
    ticket: [u8; 32],
    item: &str,
    count: u32,
) -> Result<()> {
    // 单独的线程与运行时：调用方可能本身就在异步测试里。
    std::thread::scope(|scope| {
        scope
            .spawn(|| {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()?;
                rt.block_on(async {
                    let trust = mw_network::trust::Trust::Pinned(pin.to_owned());
                    let client = LiveClient::new(addr.parse()?, trust, ticket);
                    give(&client, 1, item, count).await
                })
            })
            .join()
            .map_err(|_| anyhow::anyhow!("give thread panicked"))?
    })
}

/// 授权演示玩家（编号 7）使用 `/give`，追加到 `init-demo` 写出的访问文件。
#[allow(dead_code)]
pub fn allow_give(demo: &Path) -> Result<()> {
    let mut access = std::fs::OpenOptions::new()
        .append(true)
        .open(demo.join("access"))?;
    std::io::Write::write_all(&mut access, b"allow 7 give\n")?;
    Ok(())
}

/// 给子进程里的演示玩家发 5 块石头。演示存档是旧布局，玩家状态不落盘，每次启动都要重新备料。
#[allow(dead_code)]
pub fn stock(addr: &str, pin: &str, ticket: &[u8]) -> Result<()> {
    give_blocking(addr, pin, ticket.try_into()?, "stone", 5)
}

/// 原始 `MWC1` 放置请求帧（演示世界的主维度作用域），供按帧收发的测试使用。
#[allow(dead_code)]
pub fn place_req(ticket: &[u8], op: u64, pos: [i32; 3]) -> Result<Vec<u8>> {
    let cmd = mw_network::authority::AuthorityCommand::PlaceBlock {
        pos,
        block: "base:stone".into(),
    }
    .encode()?;
    let mut req = Vec::with_capacity(4 + 32 + 8 + 4 + cmd.len());
    req.extend_from_slice(b"MWC1");
    req.extend_from_slice(ticket);
    req.extend_from_slice(&op.to_le_bytes());
    mw_network::dimension::DimScope::main().encode_into(&mut req);
    req.extend_from_slice(&(cmd.len() as u32).to_le_bytes());
    req.extend_from_slice(&cmd);
    Ok(req)
}

/// 读出玩家分片的完整快照。
#[allow(dead_code)]
pub fn stored_player(
    dir: &Path,
    blocks: &Registry,
    player: u64,
) -> anyhow::Result<mw_player_store::PlayerState> {
    use mw_player_store::{LocalPlayers, PlayerStore};
    let (reg, _) = mw_sandbox::builtin().map_err(|e| anyhow::anyhow!("{e:?}"))?;
    let mut store = mw_save::DirStore::open_readonly(dir, blocks)?;
    let local = LocalPlayers::open(&mut store, &reg).map_err(|e| anyhow::anyhow!("{e}"))?;
    local
        .load(PlayerId(player))
        .map_err(|e| anyhow::anyhow!("{e}"))?
        .ok_or_else(|| anyhow::anyhow!("no shard"))
}

/// 在额外维度（`FileSlug`）的 `POS` 区块里放一块石头，让该维度有可站的地面。
#[allow(dead_code)]
pub fn add_dim_ground(dir: &Path, blocks: &Registry, slug: &str, at: (u8, u8, u8)) -> Result<()> {
    use mw_save::ChunkStore;
    let mut store = DirStore::open(dir, blocks)?;
    let mut chunk = Chunk::default();
    chunk.set(LocalPos::new(at.0, at.1, at.2), BlockId(1));
    store.begin_batch();
    store.in_dimension(slug, |s| s.put(POS, &chunk));
    store.flush()?;
    Ok(())
}
