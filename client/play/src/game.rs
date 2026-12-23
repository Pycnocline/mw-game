//! 游戏局主体：装配底座、可选玩法包、地形流与玩家状态。

mod loading;
mod open;

pub use loading::{LoadingReadiness, OpenRequest, OpenStage};

use crate::admin::Admin;
use crate::blocks::Hotbar;
use crate::bucket_use::bucket_use;
use crate::dimension::{DimensionInstance, DimensionTable};
use crate::life::Life;
pub use crate::output::FrameOutput;
use crate::saving::Saving;
use crate::survival::{Bindings, Survival};
use mw_player::FrameInput;
use mw_player::Player;
use mw_scene::voxel::{models::Models, slots::TextureSlots};
use mw_world::{BlockAccess, BlockId, BlockPos, Registry};
use std::sync::Arc;

/// 一局可玩体素世界的宿主。不装工厂或库网时仍可作为完整方块沙盒运行。
pub struct VoxelGame {
    pub(crate) remote_edits: Option<crate::remote::Edits>,
    pub(crate) vehicles: crate::vehicles::Vehicles,
    /// 活动维度的实例；其余维度停放在 `dims` 里。
    pub(crate) dim: DimensionInstance,
    pub(crate) dims: DimensionTable,
    pub(crate) registry: Arc<Registry>,
    /// 本局启动时冻结的只读物理注册表（与独服同源）。
    pub(crate) physics: Arc<mw_physics::PhysicsRegistry>,
    /// 本局权威受力请求队列与目标验权表。
    pub(crate) forces: crate::physics_forces::ForceHost,
    pub(crate) player: Player,
    pub(crate) hotbar: Hotbar,
    pub(crate) slots: Arc<TextureSlots>,
    pub(crate) models: Models,
    pub(crate) remote_life: Option<crate::remote_life::RemoteLife>,
    pub(crate) simulation_distance: Option<u32>,
    pub(crate) remote_sim_cap: Option<u32>,
    pub(crate) look: crate::look_extra::LookRegistry,
    pub(crate) bindings: Bindings,
    pub(crate) terrain_end: u32,
    pub(crate) saving: Option<Saving>,
    /// 单机玩家记录的读取结果与待写内容。
    pub(crate) player_slot: crate::player_record::PlayerSlot,
    /// 为真时自动存档只发出信号，由宿主在同一时刻保存世界与玩家状态。
    pub(crate) manual_autosave: bool,
    /// 单机停留留存会话计时器（仅存内存，切世界重置）。
    pub(crate) dwell: mw_world::DwellTracker,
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
    pub(crate) utility: crate::utility::UtilityState, // 实用方块的本机临时状态
    pub(crate) env: crate::environment::EnvState,
    pub(crate) times: crate::step_times::StepTimes,
    pub(crate) attack_cooldown_ms: u64,
    /// 手里拿着的东西的键，画自己的身体时用。
    pub(crate) in_hand: Option<String>,
    /// 镜头不随载具倾斜。
    pub(crate) level_view: bool,
    #[cfg(feature = "factory")]
    pub(crate) copied_recipe: Option<(Option<u32>, u16)>, // 扳手复制的配方（`None` 是自动）与各面进出
    pub(crate) swept: Option<mw_world::BlockPos>, // 按住右键时上一格做过的位置
    pub(crate) build: crate::build_tool::BuildTool,
    pub(crate) sculpt: mw_sculpt::SculptSession,
    pub(crate) sculpt_allowed: bool,
    pub(crate) sculpt_attack_was_held: bool,
    /// 联机笔刷的 `//brushat` 参数。
    pub(crate) sculpt_brush_line: Option<String>,
    pub(crate) chip_clip: crate::chip::ChipClip,
    /// 当前会话已解析的确定性玩法包装配计划。
    pub(crate) pack_plan: mw_runtime::PackPlan,
    /// 当前会话持久化用的玩法包版本记录（含休眠包）。
    pub(crate) saved_packs: mw_runtime::SavedPacks,
    /// 从当前生效装配计划导出的权威必需玩法包清单。
    pub(crate) pack_requirements: mw_runtime::PackRequirements,
    /// Tile slots by block name, built the first time a drop is drawn.
    pub(crate) feed: crate::world_feed::WorldFeed,
    pub(crate) block_tiles: std::sync::OnceLock<std::collections::HashMap<String, [u16; 6]>>,
    pub(crate) fx: crate::fx_events::FxState,
}

impl VoxelGame {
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
        if old != id {
            self.drop_lock(p);
        }
        Some(old)
    }

    /// 查询地形域里指定区块的修订号；从未经过地形域提交的区块为 0。
    pub fn terrain_chunk_rev(&self, chunk: [i32; 3]) -> u64 {
        self.dim.simulation.state().actions.terrain.rev(chunk)
    }

    /// 经地形域提交一组格子写入，推进涉及区块修订并清理被覆盖格的容器归属。
    /// 远程局或写入被拒绝（未加载、被宿主编辑检查拦截）时整批拒绝，返回空。
    pub(crate) fn commit_terrain_blocks(&mut self, sets: &[(BlockPos, BlockId)]) -> Vec<[i32; 3]> {
        let now_ms = self.dim.simulation.now_ms();
        let (touched, changed) = {
            let Some(state) = self.dim.simulation.edit(crate::actions::ACTIONS_ID) else {
                return Vec::new();
            };
            let world = self.dim.streamer.world_mut();
            let reg = &*self.registry;
            crate::actions::commit_terrain_checked(
                world,
                reg,
                &mut state.actions.terrain,
                sets,
                now_ms,
            )
        };
        for pos in changed {
            self.drop_lock(pos);
        }
        touched
    }

    /// 玩家动作经共享容器域清理。编辑工具和非玩家写入也不能遗留归属。
    pub(crate) fn drop_lock(&mut self, p: BlockPos) {
        let pos = [p.x, p.y, p.z];
        if self.locks().get(pos).is_some() {
            if let Some(state) = self.dim.simulation.edit(crate::actions::ACTIONS_ID) {
                state.base.locks.set(pos, None);
            }
        }
    }

    /// 只读访问方块注册表。
    pub fn registry(&self) -> &Registry {
        &self.registry
    }

    /// 推进一帧，不带背包：快捷栏是固定的方块表，放置不消耗，拆除没有掉落。
    pub fn frame(&mut self, input: &FrameInput, dt: f32) -> FrameOutput {
        self.prune_motions();
        self.step(input, dt, None).0
    }

    /// 推进一帧，按生存规则使用 `survival` 借来的背包。
    pub fn frame_with(
        &mut self,
        input: &FrameInput,
        dt: f32,
        survival: &mut Survival<'_>,
    ) -> FrameOutput {
        self.prune_motions();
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
        #[cfg(feature = "factory")]
        crate::wand_use::wand_use(self, input, survival, &mut out);
        if !used_door {
            bucket_use(self, input, survival, &mut out);
            crate::vehicles::vehicle_use(self, input, survival, &mut out);
        }
        out
    }
}
