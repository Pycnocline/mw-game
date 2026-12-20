//! 远程联机模式入口：跳过本地存档与地形生成，注入外部区块来源与远端权威更新。

use crate::admin::Admin;
use crate::blocks::Hotbar;
use crate::game::VoxelGame;
use crate::life::Life;
use crate::pack::PackConfig;
use crate::production::PlayState;
use crate::survival::Bindings;
use glam::Vec3;
use mw_player::{Player, PlayerConfig};
use mw_scene::voxel::models::Models;
use mw_stream::{ChunkStreamer, StreamConfig};
use mw_world::{Chunk, ChunkPos, ChunkSource, GreedyMesher, Registry};
use std::sync::Arc;

impl VoxelGame {
    /// 打开一局远程联机游戏：跳过本地存档与世界生成，使用外部提供的区块来源。
    pub fn open_remote(
        models: &Models,
        source: Arc<dyn ChunkSource + Send + Sync>,
        spawn: Vec3,
        cfg: StreamConfig,
        packs: PackConfig,
    ) -> Result<Self, String> {
        let budget = crate::game_budget::serial_budget(cfg.threads);
        Self::open_remote_with_budget(models, source, spawn, cfg, packs, budget)
    }

    /// 按本机区块预算接入远端，仅创建流式工作线程，模拟池由服务端独立分配。
    pub fn open_remote_with_budget(
        models: &Models,
        source: Arc<dyn ChunkSource + Send + Sync>,
        spawn: Vec3,
        mut cfg: StreamConfig,
        packs: PackConfig,
        budget: mw_runtime::ThreadBudget,
    ) -> Result<Self, String> {
        let enable_factory = cfg!(feature = "factory") && packs.enable_factory;
        let enable_vault = cfg!(feature = "vault") && packs.enable_vault;
        let enable_farm = cfg!(feature = "farm") && packs.enable_farm;
        let enable_husbandry = cfg!(feature = "husbandry") && packs.enable_husbandry;
        let enable_combat = cfg!(feature = "combat") && packs.enable_combat;
        let mut mounted_packs = packs.packs;
        crate::packs::append_builtin_packs(
            &mut mounted_packs,
            enable_farm,
            enable_husbandry,
            enable_combat,
        );
        let (registry, _palette, terrain_end) = crate::registry_setup::build_with(
            models,
            enable_factory,
            enable_vault,
            &mounted_packs,
        )?;
        let registry = Arc::new(registry);
        let hotbar = Hotbar::resolve(&*registry)?;
        let effective = PackConfig {
            enable_factory,
            enable_vault,
            enable_farm,
            enable_husbandry,
            enable_combat,
            packs: mounted_packs,
        };
        let simulation = PlayState::open(&registry, 0, None, effective)?;
        let env = crate::environment::EnvState::open(None);
        let actors = crate::actors::ActorsState::open(
            0,
            None,
            &simulation.state().packs,
            simulation.now_ms(),
        )?;
        let bindings = Bindings::new(&*registry, &simulation.state().base.items);
        let player = Player::new(spawn, PlayerConfig::default());
        let slots = Arc::new(crate::models::slots(&registry, models)?);
        let mapper = slots.clone();
        let profile = mw_runtime::profile::WorldProfile::default();
        let workers = mw_runtime::WorldWorkers::new(&profile, budget)?;
        cfg.threads = workers.budget().chunks;
        let streamer = ChunkStreamer::new(source, registry.clone(), Arc::new(GreedyMesher), cfg)
            .with_slots(Arc::new(move |id| mapper.slot(id)));
        Ok(Self {
            streamer,
            registry,
            player,
            hotbar,
            slots,
            models: models.clone(),
            simulation,
            look: Default::default(),
            bindings,
            falling: Default::default(),
            fluids: Default::default(),
            terrain_end,
            saving: None,
            manual_autosave: false,
            profile,
            workers,
            generator: mw_worldgen::versioning::GeneratorPin::default(),
            admin: Admin::new(0, spawn),
            life: Life::new(),
            env,
            times: Default::default(),
            actors,
            attack_cooldown_ms: 0,
            block_tiles: Default::default(),
        }
        .with_container_guards())
    }

    /// 应用远端权威区块快照：替换本地区块并触发重光照与网格重建，不标记为本地已修改。
    pub fn apply_remote_chunk(&mut self, pos: ChunkPos, chunk: Chunk) {
        self.streamer.world_mut().insert_chunk(pos, chunk);
    }

    /// 返回当前已加载的全部区块坐标快照。
    pub fn loaded_chunks(&self) -> Vec<ChunkPos> {
        self.streamer.world().loaded().collect()
    }

    /// 克隆共享的方块注册表句柄，供联机解码层使用。
    pub fn registry_arc(&self) -> Arc<Registry> {
        self.registry.clone()
    }
}
