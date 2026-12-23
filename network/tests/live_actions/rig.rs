//! `live_actions` 共用夹具：存档构造、双客户端服务与场景/背包查询辅助。

use anyhow::Result;
use mw_mod_drops::{DropsModule, DROPS_ID};
use mw_network::{
    authority::{
        hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService, CommandPerm, LiveClient,
    },
    identity::Identity,
    trust::Trust,
    Mode, Server,
};
use mw_runtime::{ModuleSet, RawCmd, WorldConfig};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::{OpId, PlayerId};
use mw_world::{BlockDef, BlockId, Chunk, ChunkPos, LocalPos, Registry};
use std::path::Path;
use std::sync::Arc;

pub const POS: ChunkPos = ChunkPos::new(0, 0, 0);

pub async fn give(client: &LiveClient, op: u64, item: &str, count: u32) -> Result<()> {
    client
        .submit_server_command(Mode::Tcp, OpId(op), &format!("/give {item} {count}"))
        .await?;
    Ok(())
}

pub fn stored_count(dir: &Path, blocks: &Registry, player: u64, item: &str) -> Result<u32> {
    let (reg, _) = mw_sandbox::builtin().map_err(|e| anyhow::anyhow!("{e:?}"))?;
    let mut store = mw_save::DirStore::open_readonly(dir, blocks)?;
    let state = mw_network::authority::load_saved_player(&mut store, &reg, PlayerId(player))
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

pub const A: [u8; 32] = [41; 32];
pub const B: [u8; 32] = [42; 32];
pub const STONE: BlockId = BlockId(1);
pub const SAND: BlockId = BlockId(2);

/// 沙在 (2,1,0) 与远处的 (12,1,0)，石头在 (1,1,2)；掉落堆在 (1.0,1.5,1.5) 米，5 件铁矿。
pub fn make_save(dir: &Path) -> Result<Registry> {
    let mut blocks = Registry::new();
    blocks.register(BlockDef::solid("base:stone", 1)).unwrap();
    blocks.register(BlockDef::solid("base:sand", 1)).unwrap();
    let names = "base:copper_ore,base:iron_ore,base:sand,base:cobble";
    let meta = WorldMeta {
        spawn: Some([0, 0, 0]),
        records: [("items.names".into(), names.into())].into(),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    let mut chunk = Chunk::default();
    for (op, id) in [
        ((0, 0, 0), STONE),
        ((2, 1, 0), SAND),
        ((1, 1, 2), STONE),
        ((0, 1, 2), STONE),
        ((12, 1, 0), SAND),
    ] {
        chunk.set(LocalPos::new(op.0, op.1, op.2), id);
    }
    store.begin_batch();
    store.put(POS, &chunk);
    let mut modules = ModuleSet::new();
    modules.add(DropsModule);
    let mut world = modules.build(WorldConfig::default()).unwrap();
    world
        .submit(RawCmd {
            target: DROPS_ID.into(),
            player: 1,
            op: 1,
            expected_revision: 0,
            payload: b"spawn 1000 1500 1500 0 0 0 1 5 0".to_vec(),
        })
        .unwrap();
    world.save(&mut store).unwrap();
    store.flush()?;
    Ok(blocks)
}

pub struct Rig {
    _home: tempfile::TempDir,
    dir: std::path::PathBuf,
    pub blocks: Registry,
    pub auth: Arc<AuthorityService>,
    pub a: LiveClient,
    pub b: LiveClient,
    scenes: std::sync::atomic::AtomicU64,
}

pub async fn rig() -> Result<Rig> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut grants = AuthorityGrants::new();
    for (ticket, player) in [(A, 7), (B, 8)] {
        grants.grant(hash_ticket(&ticket), PlayerId(player), 1, POS)?;
        grants.grant_commands(PlayerId(player), [CommandPerm::Give]);
    }
    let auth = AuthorityService::open(AuthorityConfig::new(&dir, grants))?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_authority(auth.clone());
    let trust = Trust::Pinned(id.fingerprint());
    let (a, b) = (
        LiveClient::new(server.local_addr(), trust.clone(), A),
        LiveClient::new(server.local_addr(), trust, B),
    );
    tokio::spawn(server.run());
    Ok(Rig {
        _home: home,
        dir,
        blocks,
        auth,
        a,
        b,
        scenes: 100.into(),
    })
}

impl Rig {
    pub async fn scene(&self) -> Result<mw_network::sync::View> {
        let op = OpId(
            self.scenes
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        );
        let (_, _, view) = self
            .a
            .fetch_scene(Mode::Tcp, op, POS, None, &self.blocks, None)
            .await?;
        Ok(view)
    }

    pub async fn block(&self, at: (u8, u8, u8)) -> Result<BlockId> {
        let view = self.scene().await?;
        Ok(view.scene().chunk.get(LocalPos::new(at.0, at.1, at.2)))
    }

    pub async fn expect_drop(&self, item: &str, count: u32, pos: [i32; 3]) -> Result<()> {
        let view = self.scene().await?;
        let found: Vec<_> = view.drops().filter(|d| d.item == item).collect();
        assert_eq!(found.len(), 1, "expected 1 drop for {item}, got {found:?}");
        assert_eq!((found[0].count, found[0].pos_mm), (count, pos));
        Ok(())
    }

    pub fn count(&self, player: u64, item: &str) -> Result<u32> {
        self.auth.save_at_boundary(&self.dir)?;
        Ok(stored_count(&self.dir, &self.blocks, player, item).unwrap_or(0))
    }
}
