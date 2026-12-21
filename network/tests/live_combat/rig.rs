//! 服务端战斗测试的共用存档、客户端与读数。

use anyhow::Result;
use mw_mod_combat::host::{CombatHost, COMBAT_STATE_DOMAIN};
use mw_network::authority::{
    hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants, AuthorityService, CommandPerm,
    LiveClient, PlayerMove, WildActor, WildlifeClient,
};
use mw_network::{identity::Identity, trust::Trust, Mode, Server};
use mw_runtime::{ModuleSet, StateStore, WorldConfig};
use mw_save::{ChunkStore, DirStore, WorldMeta, ENVIRONMENT_DOMAIN};
use mw_session::{OpId, PlayerId};
use mw_world::environment::{Environment, TimeOfDay, DEFAULT_DAY_MS};
use mw_world::{BlockDef, BlockId, Chunk, ChunkPos, LocalPos, Registry};
use std::path::Path;
use std::sync::Arc;

pub const TICKET: [u8; 32] = [52; 32];
pub const TICK_MS: u32 = 1000;
pub const SEED: i64 = 11;
const DIRT: BlockId = BlockId(1);

pub fn registry() -> Registry {
    let mut blocks = Registry::new();
    blocks.register(BlockDef::solid("base:dirt", 1)).unwrap();
    blocks
}

pub fn chunks() -> Vec<ChunkPos> {
    (-1..=1)
        .flat_map(|x| (-1..=1).map(move |z| ChunkPos::new(x, 0, z)))
        .collect()
}

/// 3x3 个区块：y = 0 的泥土地面，露天。世界从午夜起算，夜里露天地表也暗，敌怪可以刷出。
fn chunk() -> Chunk {
    let mut chunk = Chunk::default();
    for x in 0..16 {
        for z in 0..16 {
            chunk.set(LocalPos::new(x, 0, z), DIRT);
        }
    }
    chunk
}

/// 写入夜里的环境：新档默认从白天开始，白天露天地表是亮的，敌怪刷不出。
fn write_night(store: &mut DirStore) -> Result<()> {
    let mut env = Environment::new(DEFAULT_DAY_MS).map_err(anyhow::Error::msg)?;
    env.set_time_of_day(TimeOfDay::Midnight.phase_ms(DEFAULT_DAY_MS));
    store.write_state(ENVIRONMENT_DOMAIN, &env.to_bytes())?;
    Ok(())
}

/// 建档。`state` 是已有的 `combat_state` 域（单机存档带来的）；清单带工业线时一并注册它的方块。
fn make_save(
    dir: &Path,
    state: Option<Vec<u8>>,
    packs: &[mw_runtime::PackManifest],
) -> Result<Registry> {
    let mut blocks = registry();
    if packs.iter().any(|m| m.id == "machine") {
        let plan = mw_runtime::PackPlan {
            ordered: packs.to_vec(),
        };
        for stage in [
            mw_packs::BlockStage::Foundation,
            mw_packs::BlockStage::Structures,
            mw_packs::BlockStage::Tail,
        ] {
            mw_packs::builtin()
                .register_blocks_at(&plan, stage, &mut blocks)
                .map_err(|e| anyhow::anyhow!("{e}"))?;
        }
    }
    let meta = WorldMeta {
        spawn: Some([0, 0, 0]),
        seed: SEED,
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    store.begin_batch();
    for pos in chunks() {
        store.put(pos, &chunk());
    }
    write_night(&mut store)?;
    if let Some(bytes) = state {
        store.write_state(COMBAT_STATE_DOMAIN, &bytes)?;
    }
    let mut modules = ModuleSet::new();
    modules.add(mw_mod_drops::DropsModule);
    let world = modules.build(WorldConfig::default()).unwrap();
    world.save(&mut store).unwrap();
    store.flush()?;
    Ok(blocks)
}

/// 战斗域字节与按物品键数件数的读数。
pub type Saved = (Option<Vec<u8>>, Box<dyn Fn(&str) -> u32>);

pub struct Rig {
    pub _home: tempfile::TempDir,
    pub dir: std::path::PathBuf,
    pub blocks: Registry,
    items: Arc<mw_items::ItemRegistry>,
    pub auth: Arc<AuthorityService>,
    pub client: LiveClient,
    pub op: std::sync::atomic::AtomicU64,
    pub view: tokio::sync::Mutex<WildlifeClient>,
}

pub async fn rig(state: Option<Vec<u8>>, packs: bool) -> Result<Rig> {
    let combat = [mw_mod_combat::MANIFEST, mw_mod_economy::MANIFEST];
    rig_packs(state, if packs { combat.to_vec() } else { Vec::new() }).await
}

/// 同 [`rig`]，装配清单由调用方给。
pub async fn rig_packs(
    state: Option<Vec<u8>>,
    packs: Vec<mw_runtime::PackManifest>,
) -> Result<Rig> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir, state, &packs)?;
    let items = Arc::new(super::items::item_table(&packs));
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut grants = AuthorityGrants::new();
    for pos in chunks() {
        grants.grant(hash_ticket(&TICKET), PlayerId(7), 1, pos)?;
    }
    grants.grant_commands(PlayerId(7), [CommandPerm::Give]);
    let mut cfg = AuthorityConfig::new(&dir, grants);
    cfg.tick_ms = TICK_MS;
    if !packs.is_empty() {
        cfg.packs = packs;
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
        items,
        auth,
        client,
        op: 1000.into(),
        view: Default::default(),
    })
}

impl Rig {
    pub fn next(&self) -> OpId {
        OpId(self.op.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
    }

    /// 玩家入场并报到出生点，之后才算在线。
    pub async fn join(&self) -> Result<()> {
        let (_, spawn) = self
            .client
            .update_presence(Mode::Tcp, PlayerMove::default())
            .await?;
        // 报出第一个合法位置后租约才算在线。
        let first = PlayerMove {
            lease: spawn.lease,
            sequence: 1,
            pose: Some(spawn.pose),
        };
        self.client.update_presence(Mode::Tcp, first).await?;
        Ok(())
    }

    pub async fn cmd(&self, cmd: AuthorityCommand) -> Result<()> {
        self.client
            .submit_command(Mode::Tcp, self.next(), &cmd)
            .await?;
        Ok(())
    }

    pub async fn attack(&self, actor_id: u64) -> Result<()> {
        self.cmd(AuthorityCommand::Attack { actor_id }).await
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

    pub fn tick(&self, n: u32) -> Result<()> {
        (0..n).try_for_each(|_| self.auth.tick())
    }

    /// 经现有生物通道看到的敌怪。
    pub async fn mobs(&self) -> Result<Vec<WildActor>> {
        let mut view = self.view.lock().await;
        self.client
            .fetch_wildlife(Mode::Tcp, &mut view, &chunks())
            .await?;
        let actors = view.view().map(|v| v.actors).unwrap_or_default();
        Ok(actors
            .into_iter()
            .filter(|a| a.kind == mw_mod_combat::host::MOB_WANDERER_KIND)
            .collect())
    }

    /// 落盘后读出 `combat_state` 域字节与玩家持有的某物品件数。
    pub fn saved(&self) -> Result<Saved> {
        self.auth.save_at_boundary(&self.dir)?;
        let mut store = DirStore::open_readonly(&self.dir, &self.blocks)?;
        let bytes = store.read_state(COMBAT_STATE_DOMAIN)?;
        let items = self.items.clone();
        use mw_player_store::{LocalPlayers, PlayerStore};
        let local = LocalPlayers::open(&mut store, &items).map_err(|e| anyhow::anyhow!("{e}"))?;
        let state = local
            .load(PlayerId(7))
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
        Ok((bytes, Box::new(count)))
    }

    /// 落盘后的经济账本，按共享宿主读出；没有该域返回 `None`。
    pub fn economy(&self) -> Result<Option<mw_mod_economy::host::EconomyHost>> {
        self.auth.save_at_boundary(&self.dir)?;
        let mut store = DirStore::open_readonly(&self.dir, &self.blocks)?;
        let bytes = store.read_state(mw_mod_economy::host::ECONOMY_STATE_DOMAIN)?;
        bytes
            .map(|b| mw_mod_economy::host::EconomyHost::open(SEED as u64, Some(&b)))
            .transpose()
            .map_err(anyhow::Error::msg)
    }

    /// 落盘后的战斗状态，按共享宿主读出。
    pub fn combat(&self) -> Result<CombatHost> {
        let (bytes, _) = self.saved()?;
        let bytes = bytes.expect("战斗域应已落盘");
        struct Nobody;
        impl mw_mod_combat::host::ActorLookup for Nobody {
            fn actor(&self, _: u64) -> Option<mw_mod_combat::host::ActorInfo> {
                None
            }
        }
        Ok(CombatHost::open(SEED as u64, 0, Some(&bytes), &Nobody)
            .map_err(anyhow::Error::msg)?
            .0)
    }
}
