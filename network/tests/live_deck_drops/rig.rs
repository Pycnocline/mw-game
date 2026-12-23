//! 双客户端掉落物同步集成测试共享夹具。

use anyhow::Result;
use mw_items::{ItemRegistry, ItemStack};
use mw_network::{
    authority::{hash_ticket, AuthorityGrants, AuthorityService, LiveClient},
    identity::Identity,
    trust::Trust,
    Mode, Server,
};
use mw_player_store::decode_inv;
use mw_runtime::{ModuleSet, WorldConfig};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::{OpId, PlayerId};
use mw_world::{BlockDef, BlockId, Chunk, ChunkPos, LocalPos, Registry};
use std::path::Path;
use std::sync::Arc;

pub const A: [u8; 32] = [61; 32];
pub const B: [u8; 32] = [62; 32];
pub const POS: ChunkPos = ChunkPos::new(0, 0, 0);

pub fn items() -> ItemRegistry {
    mw_sandbox::builtin().unwrap().0
}

pub fn make_save(dir: &Path) -> Result<(Registry, BlockId)> {
    let mut blocks = Registry::new();
    let stone = blocks.register(BlockDef::solid("base:stone", 1)).unwrap();
    let meta = WorldMeta {
        spawn: Some([0, 0, 0]),
        records: [("items.names".into(), "base:berry,base:stone".into())].into(),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    let mut chunk = Chunk::default();
    for x in 0..16 {
        for z in 0..16 {
            chunk.set(LocalPos::new(x, 0, z), stone);
        }
    }
    store.begin_batch();
    store.put(POS, &chunk);
    let mut modules = ModuleSet::new();
    modules.add(mw_mod_drops::DropsModule);
    modules
        .build(WorldConfig::default())
        .unwrap()
        .save(&mut store)
        .unwrap();
    store.flush()?;
    Ok((blocks, stone))
}

pub fn seed_player(
    dir: &Path,
    blocks: &Registry,
    id: u64,
    key: &str,
    count: u32,
    fill_except: Option<u32>,
) -> Result<()> {
    let reg = items();
    let target = reg.id(key).unwrap();
    let stone = reg.id("stone").unwrap();
    let mut state = mw_player_store::PlayerState {
        player: PlayerId(id),
        revision: 1,
        position: [0.5, 1.0, 0.5],
        yaw: 0.0,
        pitch: 0.0,
        respawn: None,
        mode: mw_player_store::Mode::Survival,
        survival: mw_items::PlayerInv::new(),
        creative: mw_items::PlayerInv::new(),
        health: 20,
        air_ms: 10_000,
        diet: Vec::new(),
        dimension: mw_player_store::MAIN_DIMENSION.to_owned(),
        at: Vec::new(),
        progress: mw_items::PlayerProgress::default(),
    };
    if let Some(free) = fill_except {
        for slot in 0..state.survival.inv.len() {
            state
                .survival
                .inv
                .set(slot, Some(ItemStack::new(stone, reg.max_stack(stone))));
        }
        state.survival.inv.set(
            0,
            Some(ItemStack::new(target, reg.max_stack(target) - free)),
        );
    } else if count > 0 {
        state
            .survival
            .inv
            .set(0, Some(ItemStack::new(target, count)));
    }
    let mut store = DirStore::open(dir, blocks)?;
    let base = store
        .generation()
        .ok_or_else(|| anyhow::anyhow!("no gen"))?;
    store.begin_batch();
    mw_network::authority::stage_saved_player(&mut store, &reg, base, &[state])?;
    store.flush()?;
    Ok(())
}

pub struct Rig {
    pub auth: Arc<AuthorityService>,
    pub a: LiveClient,
    pub b: LiveClient,
    pub handle: tokio::task::JoinHandle<()>,
}

pub async fn start(dir: &Path, id: &Identity) -> Result<Rig> {
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&A), PlayerId(7), 1, POS)?;
    grants.grant(hash_ticket(&B), PlayerId(8), 1, POS)?;
    let auth = AuthorityService::open(mw_network::authority::AuthorityConfig::new(dir, grants))?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, id)
        .await?
        .with_authority(auth.clone());
    let addr = server.local_addr();
    let a = LiveClient::new(addr, Trust::Pinned(id.fingerprint()), A);
    let b = LiveClient::new(addr, Trust::Pinned(id.fingerprint()), B);
    let handle = tokio::spawn(async move {
        let _ = server.run().await;
    });
    Ok(Rig { auth, a, b, handle })
}

pub async fn crash(rig: Rig) {
    rig.handle.abort();
    drop(rig.a);
    drop(rig.b);
    drop(rig.auth);
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
}

pub async fn inv_count(c: &LiveClient, key: &str) -> Result<u32> {
    let reg = items();
    let target = reg.id(key).unwrap();
    let (_, snap) = c.fetch_inventory(Mode::Tcp).await?;
    let inv = decode_inv(&reg, &snap.data)?;
    Ok(inv
        .inv
        .slots()
        .iter()
        .flatten()
        .filter(|s| s.item == target)
        .map(|s| s.count)
        .sum())
}

pub async fn ground_piles(c: &LiveClient, blocks: &Registry, op: u64) -> Result<Vec<(u64, u32)>> {
    let (_, _, view) = c
        .fetch_scene(Mode::Tcp, OpId(op), POS, None, blocks, None)
        .await?;
    Ok(view.drops().map(|d| (d.id, d.count)).collect())
}
