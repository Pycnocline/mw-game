//! 远程联机模式入口：跳过本地存档与地形生成，注入外部区块来源与远端权威更新。

mod attack;
pub(crate) mod boat;
mod bucket;
#[cfg(feature = "factory")]
mod build;
mod casting;
mod chest;
pub(crate) mod crew;
mod dimension;
mod drawer;
mod edits;
#[cfg(feature = "farm")]
mod farm;
mod fire;
mod furnace;
mod inv;
mod open;
pub(crate) mod parked;
mod wand;
#[cfg(feature = "vault")]
pub(crate) use open::WindowAsk;
mod place;
#[cfg(feature = "factory")]
mod quick;
pub(crate) mod redo;
mod respawn;
mod spawn;
mod tell;
mod uses;
mod village;

use crate::admin::Admin;
use crate::blocks::Hotbar;
use crate::dimension::{DimensionInstance, DimensionTable};
use crate::game::VoxelGame;
use crate::host::Host;
use crate::life::Life;
use crate::pack::PackConfig;
use crate::survival::Bindings;
pub(crate) use edits::Edits;
pub use edits::RemoteClick;
use glam::Vec3;
pub use inv::{decode_server_inventory, RemoteCmd};
use mw_player::{Player, PlayerConfig};
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use mw_world::{Chunk, ChunkPos, ChunkSource, Registry};
#[cfg(feature = "factory")]
pub use quick::{QuickCmd, QuickReply};
use std::sync::Arc;
pub use tell::Tell;

/// 一个区块里改了这么多格算成批改动。
const BULK_CELLS: usize = 9;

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
        let (effective, pack_plan, pack_requirements) =
            crate::pack_manifest::prepare_pack_config(packs)?;
        let saved_packs = mw_runtime::SavedPacks::from_plan(&pack_plan);
        let (registry, _palette, terrain_end) = crate::registry_setup::build_with(
            models,
            effective.enable_factory,
            effective.enable_vault,
            &effective.packs,
        )?;
        let registry = Arc::new(registry);
        let hotbar = Hotbar::resolve(&*registry)?;
        let env = crate::environment::EnvState::open(None);
        let physics = Arc::new(crate::registry_setup::build_physics_with(
            &pack_plan,
            &effective.packs,
        )?);
        let player_cfg = PlayerConfig {
            physics: Arc::clone(&physics),
            ..PlayerConfig::default()
        };
        let player = Player::new(spawn, player_cfg);
        let slots = Arc::new(crate::tile_use::slots(&registry, models)?);
        let mapper = slots.clone();
        let profile = mw_runtime::profile::WorldProfile {
            packs: mw_pack_host::profile_packs(&pack_plan),
            ..Default::default()
        };
        let workers = mw_runtime::WorldWorkers::new(&profile, budget)?;
        cfg.threads = workers.budget().chunks;
        let host = Host::remote(&registry, effective)?;
        let dim = DimensionInstance::remote(
            &registry,
            host,
            source,
            cfg,
            Arc::new(move |id| mapper.slot(id)),
        )?;
        let bindings = Bindings::new(&*registry, &dim.simulation.state().base.items);
        Ok(Self {
            remote_edits: Some(Edits::default()),
            vehicles: Default::default(),
            utility: Default::default(),
            dim,
            dims: DimensionTable::new(),
            registry,
            physics,
            forces: Default::default(),
            player,
            hotbar,
            slots,
            models: models.clone(),
            remote_life: Some(Default::default()),
            simulation_distance: None,
            remote_sim_cap: None,
            look: Default::default(),
            bindings,
            terrain_end,
            saving: None,
            player_slot: Default::default(),
            manual_autosave: false,
            dwell: mw_world::DwellTracker::new(0),
            profile,
            #[cfg(feature = "factory")]
            industry_pool: None,
            workers,
            generator: mw_worldgen::versioning::GeneratorPin::default(),
            admin: Admin::new(0, spawn.into()),
            life: Life::new(),
            env,
            times: Default::default(),
            attack_cooldown_ms: 0,
            level_view: false,
            #[cfg(feature = "factory")]
            copied_recipe: None,
            swept: None,
            build: Default::default(),
            sculpt: Default::default(),
            sculpt_allowed: false,
            sculpt_attack_was_held: false,
            sculpt_brush_line: None,
            chip_clip: Default::default(),
            pack_plan,
            saved_packs,
            pack_requirements,
            feed: Default::default(),
            block_tiles: Default::default(),
            fx: Default::default(),
            in_hand: None,
        }
        .with_container_guards())
    }

    /// 应用远端权威区块快照：替换本地区块并触发重光照与网格重建，不标记为本地已修改。
    pub fn apply_remote_chunk(&mut self, pos: ChunkPos, mut chunk: Chunk) {
        if let Some(edits) = self.remote_edits.as_mut() {
            edits.install(pos, &mut chunk);
        }
        // 一次改了许多格（爆炸、成批施工）的区块整批换上画面，零星改动照旧立即出。
        let bulk = self.dim.streamer.world().chunk(pos).is_some_and(|old| {
            let changed = old.iter().zip(chunk.iter()).filter(|(a, b)| a.1 != b.1);
            changed.take(BULK_CELLS).count() == BULK_CELLS
        });
        self.note_remote_booms(pos, &chunk);
        self.dim.streamer.world_mut().insert_chunk(pos, chunk);
        self.ground_arrived(pos);
        if bulk {
            self.dim.streamer.swap_together();
        }
    }

    /// 返回当前已加载的全部区块坐标快照。
    pub fn loaded_chunks(&self) -> Vec<ChunkPos> {
        self.dim.streamer.world().loaded().collect()
    }

    /// 克隆共享的方块注册表句柄，供联机解码层使用。
    pub fn registry_arc(&self) -> Arc<Registry> {
        self.registry.clone()
    }
}

#[cfg(test)]
mod tests;

#[cfg(all(test, feature = "factory"))]
mod arrow_tests;
#[cfg(all(test, feature = "factory"))]
mod cover_tests;
#[cfg(test)]
mod far_tests;
#[cfg(test)]
mod inv_tests;
#[cfg(test)]
mod look_tests;
#[cfg(test)]
mod open_tests;
#[cfg(test)]
mod pick_tests;
#[cfg(test)]
mod respawn_tests;
#[cfg(test)]
mod rest_tests;
#[cfg(test)]
mod sculpt_tests;
#[cfg(test)]
mod uses_tests;
