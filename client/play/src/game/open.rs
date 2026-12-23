//! 开局：按存档、玩法包和线程预算装配一局游戏。

use super::VoxelGame;
use crate::admin::Admin;
use crate::blocks::Hotbar;
use crate::dimension::{DimensionInstance, DimensionTable};
use crate::life::Life;
use crate::pack::PackConfig;
use crate::saving;
use crate::survival::Bindings;
use mw_player::{Player, PlayerConfig};
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use mw_worldgen::versioning::DEFAULT_PRESET;
use std::path::PathBuf;
use std::sync::Arc;

impl VoxelGame {
    /// 新开一局不存档。
    pub fn new(seed: i64, cfg: StreamConfig) -> Result<Self, String> {
        Self::open(None, seed, cfg)
    }

    /// 打开一局。`save_dir` 里已有存档就接着玩，没有就新建并写入；`None` 不存档。
    pub fn open(save_dir: Option<PathBuf>, seed: i64, cfg: StreamConfig) -> Result<Self, String> {
        Self::open_with(&Models::default(), save_dir, seed, cfg)
    }

    /// 同 [`Self::open`]，另带资源包的三维模型：同名方块换成多盒子形状。
    pub fn open_with(
        models: &Models,
        save_dir: Option<PathBuf>,
        seed: i64,
        cfg: StreamConfig,
    ) -> Result<Self, String> {
        Self::open_profile(models, save_dir, seed, cfg, Default::default())
    }

    /// 同 [`Self::open_with`]，新世界按 `profile` 建立；已有存档以存档里的配置为准。
    pub fn open_profile(
        models: &Models,
        save_dir: Option<PathBuf>,
        seed: i64,
        cfg: StreamConfig,
        profile: mw_runtime::profile::WorldProfile,
    ) -> Result<Self, String> {
        let budget = crate::game_budget::serial_budget(cfg.threads);
        Self::open_profile_with_budget(models, save_dir, seed, cfg, profile, budget)
    }

    /// 同时指定本局的玩法包与宿主线程预算（默认按保留休眠策略读档）。
    pub fn open_with_packs_and_budget(
        models: &Models,
        save_dir: Option<PathBuf>,
        seed: i64,
        cfg: StreamConfig,
        profile: mw_runtime::profile::WorldProfile,
        packs: PackConfig,
        budget: mw_runtime::ThreadBudget,
    ) -> Result<Self, String> {
        let policy = mw_runtime::MissingPackPolicy::KeepDormant;
        Self::open_with_policy(models, save_dir, seed, cfg, profile, packs, budget, policy)
    }

    /// 同时指定玩法包、线程预算与缺失玩法包读档策略。
    #[allow(clippy::too_many_arguments)]
    pub fn open_with_policy(
        models: &Models,
        save_dir: Option<PathBuf>,
        seed: i64,
        cfg: StreamConfig,
        profile: mw_runtime::profile::WorldProfile,
        packs: PackConfig,
        budget: mw_runtime::ThreadBudget,
        policy: mw_runtime::MissingPackPolicy,
    ) -> Result<Self, String> {
        let selection = Some((packs, policy));
        let preset = DEFAULT_PRESET;
        Self::open_configured(
            models, save_dir, seed, cfg, profile, selection, budget, preset,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn open_configured(
        models: &Models,
        save_dir: Option<PathBuf>,
        seed: i64,
        cfg: StreamConfig,
        profile: mw_runtime::profile::WorldProfile,
        selection: Option<(PackConfig, mw_runtime::MissingPackPolicy)>,
        budget: mw_runtime::ThreadBudget,
        preset: &str,
    ) -> Result<Self, String> {
        let mut ignore = |_| {};
        Self::open_configured_with_progress(
            models,
            save_dir,
            seed,
            cfg,
            profile,
            selection,
            budget,
            preset,
            &mut ignore,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn open_configured_with_progress(
        models: &Models,
        save_dir: Option<PathBuf>,
        seed: i64,
        mut cfg: StreamConfig,
        profile: mw_runtime::profile::WorldProfile,
        selection: Option<(PackConfig, mw_runtime::MissingPackPolicy)>,
        budget: mw_runtime::ThreadBudget,
        preset: &str,
        on_stage: &mut dyn FnMut(super::OpenStage),
    ) -> Result<Self, String> {
        on_stage(super::OpenStage::SavePrepare);
        let (path, packs) = crate::saving_packs::SavePath::prepare(save_dir, selection)?;
        on_stage(super::OpenStage::PackRegistry);
        let (effective, pack_plan, pack_requirements) =
            crate::pack_manifest::prepare_pack_config(packs)?;
        let (registry, palette, terrain_end) = crate::registry_setup::build_with(
            models,
            effective.enable_factory,
            effective.enable_vault,
            &effective.packs,
        )?;
        let palette_copy = palette.clone();
        on_stage(super::OpenStage::WorldLoad);
        let mut opened = saving::open(
            path, seed, &registry, palette, profile, budget, &pack_plan, preset,
        )?;
        let saved_packs = opened.saved_packs.clone();
        let registry = Arc::new(registry);
        let hotbar = Hotbar::resolve(&*registry)?;
        let env =
            crate::environment::EnvState::open_seeded(opened.saving.as_ref(), opened.seed as u64);
        let slots = Arc::new(crate::tile_use::slots(&registry, models)?);
        let mapper = slots.clone();
        cfg.threads = opened.workers.budget().chunks;
        // 稳定世界不切分世界状态，但可对独立设备页并行。已有分区池时共享同一预算。
        #[cfg(feature = "factory")]
        let industry_pool = if effective.enable_factory && budget.sim > 1 {
            match opened.workers.pool() {
                Some(pool) => Some(pool.clone()),
                None => Some(mw_runtime::SimPool::for_budget(budget)?),
            }
        } else {
            None
        };
        let dims = DimensionTable::for_game(palette_copy, &effective, opened.seed, &cfg, &slots);
        let main_dim_id = mw_worldgen::dimension::DimensionId::main();
        let physics = Arc::new(crate::registry_setup::build_physics_with(
            &pack_plan,
            &effective.packs,
        )?);
        let mut dim = DimensionInstance::open(
            &registry,
            opened.seed,
            main_dim_id.as_str(),
            opened.saving.as_mut(),
            effective,
            opened.source,
            cfg,
            Arc::new(move |id| mapper.slot(id)),
        )?;
        if let Some(maker) = dims.maker() {
            dim.streamer
                .bind_clean_cache(main_dim_id.as_str(), opened.seed, maker.clean_cache());
        }
        let bindings = Bindings::new(&*registry, &dim.simulation.state().base.items);
        let player_cfg = PlayerConfig {
            physics: Arc::clone(&physics),
            ..PlayerConfig::default()
        };
        let mut player = Player::new(opened.feet, player_cfg);
        if let Some(m) = opened.player_motion {
            if !m.migrated_from_legacy && m.dim == main_dim_id.as_str() {
                match m.space {
                    None => {
                        player.carry(m.carried);
                        player.body.on_ground = m.on_ground;
                        player.body.crouching = m.crouching;
                    }
                    Some(sp) => {
                        let key = mw_space_store::SpaceKey(sp);
                        if dim.spaces.note_missing_space(key) {
                            player.carry(m.carried);
                            player.body.vel = glam::Vec3::ZERO;
                        }
                    }
                }
            }
        }
        let mut life = Life::new();
        life.dom.register_foods(&dim.simulation.state().base.items);
        life.respawn = opened.respawn;
        life.respawn_bed = opened.respawn_bed;
        let dwell_ms = crate::dwell::read_threshold(opened.saving.as_ref());
        let mut game = Self {
            remote_edits: None,
            vehicles: Default::default(),
            utility: Default::default(),
            dim,
            dims,
            registry,
            physics,
            forces: Default::default(),
            player,
            hotbar,
            slots,
            models: models.clone(),
            remote_life: None,
            simulation_distance: None,
            remote_sim_cap: None,
            look: Default::default(),
            bindings,
            terrain_end,
            saving: opened.saving,
            player_slot: crate::player_record::PlayerSlot::new(opened.player_record),
            manual_autosave: false,
            dwell: mw_world::DwellTracker::new(dwell_ms),
            profile: opened.profile,
            #[cfg(feature = "factory")]
            industry_pool,
            workers: opened.workers,
            generator: opened.pin,
            admin: Admin::new(opened.seed, opened.spawn),
            life,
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
        .with_container_guards()
        .with_dimensions()?;
        game.apply_default_spawn_ticket();
        Ok(game)
    }
}
