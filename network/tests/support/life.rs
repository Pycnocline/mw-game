//! 生命类命令测试共用：带木门与床的小世界、预置饮食与体征分片、读盘与读背包辅助。
//! 分片的字节布局在这里按文档独立写出，不调用服务端的编码函数。
use anyhow::{anyhow, Result};
use mw_mod_vitals::{VitalsConfig, VitalsRec, VitalsState, VitalsSystem};
use mw_network::{
    authority::{hash_ticket, AuthorityGrants, CommandPerm, LiveClient},
    Mode,
};
use mw_runtime::{ModuleSet, RawCmd, Reader, StateStore, System, WorldConfig, Writer};
use mw_sandbox::{bed::BED_BLOCK, doors::*};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::PlayerId;
use mw_world::{BlockDef, BlockId, Chunk, ChunkPos, LocalPos, Registry};
use std::path::Path;

pub const A: [u8; 32] = [43; 32];
pub const P: u64 = 7;
/// 触达内的木门（下半格），关着；上半格在其上一格。
pub const DOOR: [i32; 3] = [2, 1, 1];
/// 触达内的床。
pub const BED: [i32; 3] = [1, 1, 2];
/// 触达内的篝火。
pub const FIRE: [i32; 3] = [0, 1, 3];
/// 远在触达之外的木门。
pub const FAR_DOOR: [i32; 3] = [14, 1, 1];

fn id_of(blocks: &Registry, name: &str) -> BlockId {
    mw_world::BlockRegistry::lookup(blocks, name).expect("registered")
}

/// 建分代存档：y=0 一层石头地，`DOOR`、`FAR_DOOR` 各一扇关着的门，`BED` 一张床，`FIRE` 一堆篝火。
pub fn make_save(dir: &Path) -> Result<Registry> {
    let mut blocks = Registry::new();
    blocks.register(BlockDef::solid("base:stone", 1)).unwrap();
    register_door_blocks(&mut blocks).map_err(|e| anyhow!(e))?;
    mw_sandbox::bed::register_bed_block(&mut blocks).map_err(|e| anyhow!(e))?;
    mw_sandbox::campfire::register_campfire_blocks(&mut blocks).map_err(|e| anyhow!(e))?;
    let meta = WorldMeta {
        spawn: Some([0, 0, 0]),
        records: [(
            "items.names".into(),
            "base:copper_ore,base:iron_ore,base:bed".into(),
        )]
        .into(),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    let mut chunk = Chunk::default();
    let mut put = |at: [i32; 3], name: &str| {
        let [x, y, z] = at.map(|c| c as u8);
        chunk.set(LocalPos::new(x, y, z), id_of(&blocks, name));
    };
    for x in 0..16 {
        for z in 0..16 {
            put([x, 0, z], "base:stone");
        }
    }
    for door in [DOOR, FAR_DOOR] {
        put(door, WOODEN_DOOR_LOWER_CLOSED);
        put([door[0], door[1] + 1, door[2]], WOODEN_DOOR_UPPER_CLOSED);
    }
    put(BED, BED_BLOCK);
    put(FIRE, mw_sandbox::campfire::CAMPFIRE);
    store.begin_batch();
    store.put(ChunkPos::new(0, 0, 0), &chunk);
    let mut modules = ModuleSet::new();
    modules.add(mw_mod_drops::DropsModule);
    let mut world = modules.build(WorldConfig::default()).unwrap();
    let spawn = b"spawn 1000 8000 3000 8000 0 0 1 5 0".to_vec();
    world
        .submit(RawCmd {
            target: mw_mod_drops::DROPS_ID.into(),
            player: 1,
            op: 1,
            expected_revision: 0,
            payload: spawn,
        })
        .unwrap();
    world.save(&mut store).unwrap();
    store.flush()?;
    Ok(blocks)
}

/// 玩家 7 的授权：只有出生区块，可 `give` 备料，可选再加 `time`。
pub fn grants(time: bool) -> Result<AuthorityGrants> {
    let mut g = AuthorityGrants::new();
    g.grant(hash_ticket(&A), PlayerId(P), 1, ChunkPos::new(0, 0, 0))?;
    let mut perms = vec![CommandPerm::Give];
    perms.extend(time.then_some(CommandPerm::Time));
    g.grant_commands(PlayerId(P), perms);
    Ok(g)
}

fn write(dir: &Path, blocks: &Registry, f: impl FnOnce(&mut DirStore) -> Result<()>) -> Result<()> {
    let mut store = DirStore::open(dir, blocks)?;
    store.begin_batch();
    f(&mut store)?;
    ChunkStore::flush(&mut store)?;
    Ok(())
}

fn index(ids: &[u64]) -> Vec<u8> {
    let mut w = Writer::new();
    w.u8(1).u32(ids.len() as u32);
    ids.iter().for_each(|id| {
        w.u64(*id);
    });
    w.finish()
}

/// 预置玩家的饮食分片：稳定修订 `rev`，文本如 `standard 10`。
pub fn seed_diet(dir: &Path, blocks: &Registry, rev: u64, text: &str) -> Result<()> {
    let mut w = Writer::new();
    w.u8(1).u64(P).u64(rev).bytes(text.as_bytes());
    write(dir, blocks, |s| {
        s.write_state(&format!("authority-diet-{P}"), &w.finish())?;
        Ok(s.write_state("authority-diet-index", &index(&[P]))?)
    })
}

/// 预置玩家的体征分片：生命 `health`，其余为新玩家默认，稳定修订 1。
pub fn seed_vitals(dir: &Path, blocks: &Registry, health: u32) -> Result<()> {
    let cfg = VitalsConfig::default();
    let mut rec = VitalsRec::fresh(&cfg);
    rec.snap.health = health;
    let mut state = VitalsState::new(cfg);
    state.insert(P, rec, 0);
    let body = VitalsSystem::with_state(state).save();
    let mut w = Writer::new();
    w.u8(1).u64(P).u64(1).u8(0).bytes(&body);
    write(dir, blocks, |s| {
        s.write_state(&format!("authority-vitals-{P}"), &w.finish())?;
        Ok(s.write_state("authority-vitals-index", &index(&[P]))?)
    })
}

fn read_state(dir: &Path, blocks: &Registry, domain: &str) -> Result<Vec<u8>> {
    let mut store = DirStore::open_readonly(dir, blocks)?;
    store
        .read_state(domain)?
        .ok_or_else(|| anyhow!("{domain} missing"))
}

/// 盘上玩家饮食分片的 `(稳定修订, 文本)`。
pub fn diet_on_disk(dir: &Path, blocks: &Registry) -> Result<(u64, String)> {
    let bytes = read_state(dir, blocks, &format!("authority-diet-{P}"))?;
    let mut r = Reader::new(&bytes);
    let bad = |e: String| anyhow!(e);
    assert_eq!(r.u8().map_err(bad)?, 1);
    assert_eq!(r.u64().map_err(bad)?, P);
    let rev = r.u64().map_err(bad)?;
    let text = std::str::from_utf8(r.bytes().map_err(bad)?)?.to_owned();
    Ok((rev, text))
}

/// 盘上玩家体征分片里的生命值。
pub fn health_on_disk(dir: &Path, blocks: &Registry) -> Result<u32> {
    let bytes = read_state(dir, blocks, &format!("authority-vitals-{P}"))?;
    let mut r = Reader::new(&bytes);
    let bad = |e: String| anyhow!(e);
    r.u8().map_err(bad)?;
    r.u64().map_err(bad)?;
    r.u64().map_err(bad)?;
    assert_eq!(r.u8().map_err(bad)?, 0, "没有死亡通知");
    let sys = VitalsSystem::new(VitalsConfig::default())
        .restore(1, r.bytes().map_err(bad)?)
        .map_err(|e| anyhow!(e))?;
    Ok(sys.state().rec(P).ok_or_else(|| anyhow!("rec"))?.health())
}

/// 盘上某格的方块名。
pub fn block_on_disk(dir: &Path, blocks: &Registry, at: [i32; 3]) -> Result<String> {
    let mut store = DirStore::open_readonly(dir, blocks)?;
    let chunk =
        ChunkStore::get(&mut store, ChunkPos::new(0, 0, 0))?.ok_or_else(|| anyhow!("chunk"))?;
    let [x, y, z] = at.map(|c| c as u8);
    let id = chunk.get(LocalPos::new(x, y, z));
    let def = mw_world::BlockRegistry::def(blocks, id).ok_or_else(|| anyhow!("def"))?;
    Ok(def.name.clone())
}

/// 背包主格里第一个放着 `item` 的格号，以及全部主格与收纳包里该物品的总数。
pub async fn find(client: &LiveClient, item: &str) -> Result<(Option<u16>, u32)> {
    let (_, snap) = client.fetch_inventory(Mode::Tcp).await?;
    let reg = mw_sandbox::builtin().map_err(|e| anyhow!("{e:?}"))?.0;
    let inv = mw_player_store::decode_inv(&reg, &snap.data)?;
    let id = reg.id(item).ok_or_else(|| anyhow!("item {item}"))?;
    let slot = inv
        .inv
        .slots()
        .iter()
        .position(|s| s.as_ref().is_some_and(|s| s.item == id));
    let total = inv
        .inv
        .slots()
        .iter()
        .chain(inv.pack.slots())
        .flatten()
        .filter(|s| s.item == id)
        .map(|s| s.count)
        .sum();
    Ok((slot.map(|s| s as u16), total))
}

/// 开服：`tune` 可改配置（步长、新玩家饮食强度）。
pub async fn start_with(
    dir: &Path,
    id: &mw_network::identity::Identity,
    grants: AuthorityGrants,
    tune: impl FnOnce(&mut mw_network::authority::AuthorityConfig),
) -> Result<(super::death::Up, std::net::SocketAddr)> {
    use mw_network::authority::{AuthorityConfig, AuthorityService};
    let mut cfg = AuthorityConfig::new(dir, grants);
    tune(&mut cfg);
    let auth = AuthorityService::open(cfg)?;
    let server = mw_network::Server::bind("127.0.0.1:0".parse()?, Mode::Auto, id)
        .await?
        .with_authority(auth.clone());
    let addr = server.local_addr();
    let client = LiveClient::new(addr, mw_network::trust::Trust::Pinned(id.fingerprint()), A);
    let handle = tokio::spawn(async move {
        let _ = server.run().await;
    });
    let up = super::death::Up {
        auth,
        client,
        handle,
    };
    Ok((up, addr))
}
