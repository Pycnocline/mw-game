//! 游戏局主体：装配底座、可选玩法包、地形流与玩家状态。

use crate::admin::Admin;
use crate::blocks::Hotbar;
use crate::bucket_use::bucket_use;
use crate::dimension::{DimensionInstance, DimensionTable};
use crate::life::Life;
pub use crate::output::FrameOutput;
use crate::pack::PackConfig;
use crate::saving::{self, Saving};
use crate::survival::{Bindings, Survival};
use mw_player::FrameInput;
use mw_player::{Player, PlayerConfig};
use mw_scene::voxel::{models::Models, slots::TextureSlots};
use mw_stream::StreamConfig;
use mw_world::{BlockAccess, BlockId, BlockPos, Registry};
use mw_worldgen::versioning::DEFAULT_PRESET;
use std::path::PathBuf;
use std::sync::Arc;

/// 一局可玩体素世界的宿主。不装工厂或库网时仍可作为完整方块沙盒运行。
pub struct VoxelGame {
    pub(crate) remote_edits: Option<crate::remote::Edits>,
    pub(crate) vehicles: crate::vehicles::Vehicles,
    /// 活动维度的实例；其余维度停放在 `dims` 里。
    pub(crate) dim: DimensionInstance,
    /// 维度实例表。
    pub(crate) dims: DimensionTable,
    pub(crate) registry: Arc<Registry>,
    pub(crate) player: Player,
    pub(crate) hotbar: Hotbar,
    pub(crate) slots: Arc<TextureSlots>,
    pub(crate) models: Models,
    pub(crate) remote_life: Option<crate::remote_life::RemoteLife>,
    pub(crate) look: crate::look_extra::LookRegistry,
    pub(crate) bindings: Bindings,
    pub(crate) terrain_end: u32,
    pub(crate) saving: Option<Saving>,
    /// 单机玩家记录的读取结果与待写内容。
    pub(crate) player_slot: crate::player_record::PlayerSlot,
    /// 为真时自动存档只发出信号，由宿主在同一时刻保存世界与玩家状态。
    pub(crate) manual_autosave: bool,
    /// 世界类型：读档取存档里的，新开取传入的。
    pub profile: mw_runtime::profile::WorldProfile,
    /// 出生点搜索和模拟任务共享的本局调度资源。
    #[cfg(feature = "factory")]
    pub(crate) industry_pool: Option<mw_runtime::SimPool>,
    pub(crate) workers: mw_runtime::WorldWorkers,
    /// 存档钉选的生成器版本与预设。
    pub(crate) generator: mw_worldgen::versioning::GeneratorPin,
    pub(crate) admin: Admin,
    pub(crate) life: Life,
    /// 实用方块的本机临时状态。
    pub(crate) utility: crate::utility::UtilityState,
    pub(crate) env: crate::environment::EnvState,
    pub(crate) times: crate::step_times::StepTimes,
    pub(crate) attack_cooldown_ms: u64,
    /// 扳手复制的配方选择（`None` 是自动）与各面进出设置。
    #[cfg(feature = "factory")]
    pub(crate) copied_recipe: Option<(Option<u32>, u16)>,
    pub(crate) swept: Option<mw_world::BlockPos>, // 按住右键时上一格做过的位置
    pub(crate) build: crate::build_tool::BuildTool,
    /// 当前会话已解析的确定性玩法包装配计划。
    pub(crate) pack_plan: mw_runtime::PackPlan,
    /// 当前会话持久化用的玩法包版本记录（含休眠包）。
    pub(crate) saved_packs: mw_runtime::SavedPacks,
    /// 从当前生效装配计划导出的权威必需玩法包清单。
    pub(crate) pack_requirements: mw_runtime::PackRequirements,
    /// Tile slots by block name, built the first time a drop is drawn.
    pub(crate) feed: crate::world_feed::WorldFeed,
    pub(crate) block_tiles: std::sync::OnceLock<std::collections::HashMap<String, [u16; 6]>>,
}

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
        mut cfg: StreamConfig,
        profile: mw_runtime::profile::WorldProfile,
        selection: Option<(PackConfig, mw_runtime::MissingPackPolicy)>,
        budget: mw_runtime::ThreadBudget,
        preset: &str,
    ) -> Result<Self, String> {
        let (path, packs) = crate::saving_packs::SavePath::prepare(save_dir, selection)?;
        let (effective, pack_plan, pack_requirements) =
            crate::pack_manifest::prepare_pack_config(packs)?;
        let (registry, palette, terrain_end) = crate::registry_setup::build_with(
            models,
            effective.enable_factory,
            effective.enable_vault,
            &effective.packs,
        )?;
        let palette_copy = palette.clone();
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
        let dim = DimensionInstance::open(
            &registry,
            opened.seed,
            opened.saving.as_mut(),
            effective,
            opened.source,
            cfg,
            Arc::new(move |id| mapper.slot(id)),
        )?;
        let bindings = Bindings::new(&*registry, &dim.simulation.state().base.items);
        let player = Player::new(opened.feet, PlayerConfig::default());
        let mut life = Life::new();
        life.dom.register_foods(&dim.simulation.state().base.items);
        life.respawn = opened.respawn;
        life.respawn_bed = opened.respawn_bed;
        Self {
            remote_edits: None,
            vehicles: Default::default(),
            utility: Default::default(),
            dim,
            dims,
            registry,
            player,
            hotbar,
            slots,
            models: models.clone(),
            remote_life: None,
            look: Default::default(),
            bindings,
            terrain_end,
            saving: opened.saving,
            player_slot: crate::player_record::PlayerSlot::new(opened.player_record),
            manual_autosave: false,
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
            #[cfg(feature = "factory")]
            copied_recipe: None,
            swept: None,
            build: Default::default(),
            pack_plan,
            saved_packs,
            pack_requirements,
            feed: Default::default(),
            block_tiles: Default::default(),
        }
        .with_container_guards()
        .with_dimensions()
    }

    /// 停用指定接线模块；保留状态并使后续访问按降级路径处理。
    pub fn disable_module(&mut self, id: &str) -> Result<(), String> {
        self.dim.simulation.disable(id)
    }

    /// 世界里一格的方块，区块未加载时为 `None`。
    pub fn block(&self, p: BlockPos) -> Option<BlockId> {
        self.dim.streamer.world().block(p)
    }

    /// 改一格方块。玩家挖放之外的写入（机器、命令等）走这里，和玩家编辑一样会存档。
    pub fn set_block(&mut self, p: BlockPos, id: BlockId) -> Option<BlockId> {
        let old = self
            .dim
            .streamer
            .world_mut()
            .set_block_with(p, id, &*self.registry)?;
        // 玩家动作经共享容器域清理。编辑工具和非玩家写入也不能遗留归属。
        let pos = [p.x, p.y, p.z];
        if old != id && self.chests().locks.get(pos).is_some() {
            if let Some(state) = self.dim.simulation.edit(crate::actions::ACTIONS_ID) {
                state.base.chests.locks.set(pos, None);
            }
        }
        Some(old)
    }

    /// 只读访问方块注册表。
    pub fn registry(&self) -> &Registry {
        &self.registry
    }

    /// 推进一帧，不带背包：快捷栏是固定的方块表，放置不消耗，拆除没有掉落。
    pub fn frame(&mut self, input: &FrameInput, dt: f32) -> FrameOutput {
        self.step(input, dt, None).0
    }

    /// 推进一帧，按生存规则使用 `survival` 借来的背包。
    pub fn frame_with(
        &mut self,
        input: &FrameInput,
        dt: f32,
        survival: &mut Survival<'_>,
    ) -> FrameOutput {
        let (mut out, used_door) = self.step(input, dt, Some(&mut *survival));
        if self.remote_edits.is_some() {
            return out;
        }
        #[cfg(feature = "factory")]
        {
            out.label = crate::labeler_use::label_request(self, input, survival, out.target);
            if !used_door {
                crate::arrow_use::arrow_use(self, input, survival, &mut out);
            }
        }
        crate::drawer_use::depth_kit_use(self, input, survival, &mut out);
        if !used_door {
            bucket_use(self, input, survival, &mut out);
            crate::vehicles::boat_use(self, input, survival, &mut out);
        }
        out
    }
}
