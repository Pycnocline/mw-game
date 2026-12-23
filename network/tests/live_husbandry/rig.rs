//! 服务端畜牧测试的共用存档、客户端与参考宿主。

use crate::refs::active_count;
use anyhow::Result;
use mw_mod_husbandry::host::{
    PenPos, FLEECE_ITEM, FLEECE_ITEM_JSON, HUSBANDRY_DOMAIN, ITEMS_JSON, RECIPES_JSON,
};
use mw_network::authority::{
    hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants, AuthorityService, CommandPerm,
    LiveClient,
};
use mw_network::{identity::Identity, trust::Trust, Mode, Server};
use mw_runtime::{ModuleSet, StateStore, WorldConfig};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::{OpId, PlayerId};
use mw_world::{BlockDef, BlockId, Chunk, ChunkPos, LocalPos, Registry};
use std::path::Path;
use std::sync::Arc;

pub const TICKET: [u8; 32] = [52; 32];
pub const POS: ChunkPos = ChunkPos::new(0, 0, 0);
pub const DIRT: BlockId = BlockId(1);
pub const TICK_MS: u32 = 1000;
/// 地面泥土在 (2,0,0)，饲槽放在它上方。
pub const GROUND: [i32; 3] = [2, 0, 0];
pub const TROUGH_AT: [i32; 3] = [2, 1, 0];
pub const SEED: i64 = 13;
pub fn registry() -> Registry {
    let mut blocks = Registry::new();
    blocks.register(BlockDef::solid("base:dirt", 1)).unwrap();
    blocks
}

pub fn ground() -> Chunk {
    let mut chunk = Chunk::default();
    for x in 0..4 {
        chunk.set(LocalPos::new(x, 0, 0), DIRT);
    }
    chunk
}

pub fn pen_pos() -> PenPos {
    TROUGH_AT
}

/// 存档里已经有的单机内容。
#[derive(Default)]
pub struct Saved {
    /// `husbandry_state` 域字节；有则像单机存档一样带着畜牧方块并摆好饲槽。
    pub domain: Option<Vec<u8>>,
    /// 已有的生物三个旧域。
    pub actors: Vec<(&'static str, Vec<u8>)>,
}

pub fn make_save(dir: &Path, saved: &Saved, blocks_in_save: bool) -> Result<Registry> {
    let mut blocks = registry();
    if blocks_in_save {
        mw_mod_husbandry::host::register_blocks(&mut blocks).unwrap();
    }
    let meta = WorldMeta {
        spawn: Some([0, 0, 0]),
        seed: SEED,
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    let mut chunk = ground();
    if saved.domain.is_some() {
        // 单机存档：饲槽已经摆在泥土上方，方块表里它排在泥土之后。
        chunk.set(LocalPos::new(2, 1, 0), BlockId(2));
    }
    store.begin_batch();
    store.put(POS, &chunk);
    if let Some(bytes) = &saved.domain {
        store.write_state(HUSBANDRY_DOMAIN, bytes)?;
    }
    for (name, bytes) in &saved.actors {
        store.write_state(name, bytes)?;
    }
    let mut modules = ModuleSet::new();
    modules.add(mw_mod_drops::DropsModule);
    let world = modules.build(WorldConfig::default()).unwrap();
    world.save(&mut store).unwrap();
    store.flush()?;
    Ok(blocks)
}

pub struct Rig {
    pub _home: tempfile::TempDir,
    pub dir: std::path::PathBuf,
    pub blocks: Registry,
    pub auth: Arc<AuthorityService>,
    pub client: LiveClient,
    pub op: std::sync::atomic::AtomicU64,
}

pub async fn rig(saved: Saved, blocks_in_save: bool) -> Result<Rig> {
    rig_with(saved, blocks_in_save, true).await
}

pub async fn rig_with(saved: Saved, blocks_in_save: bool, packs: bool) -> Result<Rig> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let mut blocks = make_save(&dir, &saved, blocks_in_save)?;
    if !blocks_in_save {
        // 服务端会把畜牧方块补进方块表末尾，客户端解码也按同样的顺序。
        mw_mod_husbandry::host::ensure_blocks(&mut blocks).unwrap();
    }
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&TICKET), PlayerId(7), 1, POS)?;
    grants.grant_commands(PlayerId(7), [CommandPerm::Give]);
    let mut cfg = AuthorityConfig::new(&dir, grants);
    cfg.tick_ms = TICK_MS;
    if packs {
        cfg.packs = vec![mw_mod_husbandry::MANIFEST];
    }
    let auth = AuthorityService::open(cfg)?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_authority(auth.clone());
    let client = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), TICKET);
    tokio::spawn(server.run());
    Ok(Rig {
        _home: home,
        dir,
        blocks,
        auth,
        client,
        op: 1000.into(),
    })
}

impl Rig {
    pub fn next(&self) -> OpId {
        OpId(self.op.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
    }

    pub async fn cmd(&self, cmd: AuthorityCommand) -> Result<()> {
        self.client
            .submit_command(Mode::Tcp, self.next(), &cmd)
            .await?;
        Ok(())
    }

    pub async fn give(&self, item: &str, count: u32) -> Result<()> {
        self.client
            .submit_server_command(Mode::Tcp, self.next(), &format!("/give {item} {count}"))
            .await?;
        Ok(())
    }

    pub async fn select(&self, slot: u16) -> Result<()> {
        self.cmd(AuthorityCommand::Inv {
            kind: 3,
            slot,
            slot2: 0,
            button: 0,
            expect_rev: 0,
        })
        .await
    }

    pub async fn use_block(&self, pos: [i32; 3]) -> Result<()> {
        self.cmd(AuthorityCommand::Use {
            pos,
            face: 2,
            hand: 0,
            look: mw_network::authority::LOOK_NONE,
            expect_chunk_rev: 0,
        })
        .await
    }

    pub async fn break_block(&self, pos: [i32; 3]) -> Result<()> {
        self.cmd(AuthorityCommand::Break {
            pos,
            face: 2,
            expect_chunk_rev: 0,
        })
        .await
    }

    pub async fn tend(&self, actor_id: u64) -> Result<()> {
        self.cmd(AuthorityCommand::TendAnimal { actor_id }).await
    }

    pub async fn block(&self, at: (u8, u8, u8)) -> Result<BlockId> {
        let (_, _, view) = self
            .client
            .fetch_scene(Mode::Tcp, self.next(), POS, None, &self.blocks, None)
            .await?;
        Ok(view.scene().chunk.get(LocalPos::new(at.0, at.1, at.2)))
    }

    pub async fn drop_sum(&self, item: &str) -> Result<u32> {
        let (_, _, view) = self
            .client
            .fetch_scene(Mode::Tcp, self.next(), POS, None, &self.blocks, None)
            .await?;
        let full = format!("base:{item}");
        Ok(view
            .drops()
            .filter(|d| d.item == item || d.item == full)
            .map(|d| d.count)
            .sum())
    }

    pub fn tick(&self, n: u32) -> Result<()> {
        (0..n).try_for_each(|_| self.auth.tick())
    }

    /// 落盘后读出 `husbandry_state` 域字节、活动个体数与玩家持有的某物品件数。
    pub fn saved(&self) -> Result<(Vec<u8>, usize, impl Fn(&str) -> u32)> {
        self.auth.save_at_boundary(&self.dir)?;
        let mut store = DirStore::open_readonly(&self.dir, &self.blocks)?;
        let bytes = store.read_state(HUSBANDRY_DOMAIN)?.unwrap_or_default();
        let alive = active_count(&mut store)?;
        let mut catalog = mw_items::Catalog::default();
        mw_sandbox::append_items(&mut catalog).unwrap();
        catalog.append(ITEMS_JSON, RECIPES_JSON).unwrap();
        if !catalog.has_item(FLEECE_ITEM) {
            catalog
                .append(FLEECE_ITEM_JSON, r#"{"recipes":[]}"#)
                .unwrap();
        }
        let (items, _) = catalog.build().unwrap();
        // 玩家从没连过时没有分片，件数都是零。
        let state = mw_network::authority::load_saved_player(&mut store, &items, PlayerId(7))
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        let count = move |key: &str| {
            let id = items.id(key).unwrap();
            state.as_ref().map_or(0, |state| {
                state
                    .survival
                    .inv
                    .slots()
                    .iter()
                    .chain(state.survival.pack.slots())
                    .flatten()
                    .filter(|s| s.item == id)
                    .map(|s| s.count)
                    .sum()
            })
        };
        Ok((bytes, alive, count))
    }
}
