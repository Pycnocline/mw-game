//! 世界打开阶段回报、不推进游戏时间的区块预热与可操作就绪判定。

use super::VoxelGame;
use crate::pack::PackConfig;
use mw_scene::voxel::models::Models;
use mw_stream::{StreamConfig, StreamUpdate};
use mw_world::{fluid, BlockPos, ChunkPos};
use std::path::PathBuf;

/// 开局装配期间对外报告的阶段。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenStage {
    /// 校验或准备存档路径与玩法包选择。
    SavePrepare,
    /// 解析玩法包并登记方块与材质槽位。
    PackRegistry,
    /// 打开或生成世界、维度与玩家状态。
    WorldLoad,
}

/// 带阶段回调的开局请求参数。
pub struct OpenRequest<'a> {
    pub models: &'a Models,
    pub save_dir: Option<PathBuf>,
    pub seed: i64,
    pub cfg: StreamConfig,
    pub profile: mw_runtime::profile::WorldProfile,
    pub packs: Option<(PackConfig, mw_runtime::MissingPackPolicy)>,
    pub budget: mw_runtime::ThreadBudget,
    pub preset: Option<&'a str>,
}

/// 出生点或读档位置周围一圈区块的就绪统计。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoadingReadiness {
    /// 已同时完成加载与网格化的目标区块数。
    pub done: usize,
    /// 目标区块总数（玩家所在 3×3 水平邻域，以及脚下方块所在区块）。
    pub total: usize,
    /// 是否属于飞行、水中或载具状态（无需等待站在实地上）。
    pub ground_exempt: bool,
    /// 出生点/读档位置周围地形、碰撞与可见网格是否已就绪，可交还控制权。
    pub ready: bool,
}

impl VoxelGame {
    /// 按给定请求打开世界，并在进入各阶段时调用 `on_stage`。
    pub fn open_with_progress(
        req: OpenRequest<'_>,
        mut on_stage: impl FnMut(OpenStage),
    ) -> Result<Self, String> {
        let preset = req
            .preset
            .unwrap_or(mw_worldgen::versioning::DEFAULT_PRESET);
        Self::open_configured_with_progress(
            req.models,
            req.save_dir,
            req.seed,
            req.cfg,
            req.profile,
            req.packs,
            req.budget,
            preset,
            &mut on_stage,
        )
    }

    /// 仅推进区块流一步，不推进角色物理、时钟或工业模拟，避免把加载耗时算作游戏时间。
    pub fn loading_stream_step(&mut self) -> StreamUpdate {
        let camera = self.player.camera();
        self.stream_around(&camera)
    }

    /// 检查玩家当前位置与周围 3×3 区块是否已加载且网格化。
    ///
    /// 飞行、水中或载具上的存档跳过接地等待；其余存档在脚下与邻域区块全部加载并
    /// 网格化后即可交还控制权，避免半空中或未落稳的存档永久卡在加载页。
    pub fn loading_readiness(&self) -> LoadingReadiness {
        let feet = self.player.body.pos;
        let eye = self.player.camera().eye;
        let feet_cell = BlockPos::new(
            feet.x.floor() as i32,
            feet.y.floor() as i32,
            feet.z.floor() as i32,
        );
        let below_cell = BlockPos::new(
            feet.x.floor() as i32,
            (feet.y - 0.1).floor() as i32,
            feet.z.floor() as i32,
        );
        let cc = feet_cell.chunk();
        let below_chunk = below_cell.chunk();
        let mut targets = Vec::with_capacity(10);
        for dz in -1..=1 {
            for dx in -1..=1 {
                targets.push(ChunkPos::new(cc.x + dx, cc.y, cc.z + dz));
            }
        }
        if !targets.contains(&below_chunk) {
            targets.push(below_chunk);
        }

        let mut done = 0usize;
        for &pos in &targets {
            if self.is_chunk_loaded(pos) && self.is_chunk_meshed(pos) {
                done += 1;
            }
        }
        let total = targets.len();
        let all_chunks_ready = done == total;
        let world = self.dim.streamer.world();
        let in_liquid = self.player.body.in_liquid
            || self.player.body.head_in_liquid
            || fluid::submerged_in(world, self.registry(), feet.as_vec3().to_array()).is_some()
            || fluid::submerged_in(world, self.registry(), eye.as_vec3().to_array()).is_some();
        let ground_exempt = self.player.body.flying
            || in_liquid
            || self.driving().is_some()
            || self.riding().is_some();

        // 只要目标 3×3 与脚下区块全部加载并完成网格化，碰撞与可见网格即已就绪；
        // 飞行、水中、载具及半空读档都不会因未站在实地上而永久阻塞。
        let ready = all_chunks_ready && self.is_chunk_loaded(below_chunk);
        LoadingReadiness {
            done,
            total,
            ground_exempt,
            ready,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_worldgen::versioning::DEFAULT_PRESET;

    fn open_memory(seed: i64) -> (VoxelGame, Vec<OpenStage>) {
        let mut stages = Vec::new();
        let cfg = StreamConfig {
            radius_h: 2,
            radius_v: 1,
            threads: 1,
            ..Default::default()
        };
        let game = VoxelGame::open_with_progress(
            OpenRequest {
                models: &Models::default(),
                save_dir: None,
                seed,
                cfg,
                profile: mw_runtime::profile::WorldProfile::stable(),
                packs: None,
                budget: crate::game_budget::serial_budget(1),
                preset: Some(DEFAULT_PRESET),
            },
            |s| stages.push(s),
        )
        .unwrap();
        (game, stages)
    }

    fn wait_ready(game: &mut VoxelGame) -> LoadingReadiness {
        for _ in 0..400 {
            let _ = game.loading_stream_step();
            let r = game.loading_readiness();
            if r.ready {
                return r;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        game.loading_readiness()
    }

    #[test]
    fn open_reports_ordered_stages_and_loading_stream_does_not_advance_game_time() {
        let (mut game, stages) = open_memory(1337);
        assert_eq!(
            stages,
            vec![
                OpenStage::SavePrepare,
                OpenStage::PackRegistry,
                OpenStage::WorldLoad,
            ]
        );
        let t0 = game.global_time_ms();
        let readiness = wait_ready(&mut game);
        assert!(readiness.ready, "spawn ring not ready: {readiness:?}");
        assert_eq!(readiness.done, readiness.total);
        assert!(readiness.total >= 9);
        assert_eq!(game.global_time_ms(), t0);
    }

    #[test]
    fn flying_water_and_airborne_saves_do_not_hang_waiting_for_ground() {
        let (mut game, _) = open_memory(42);
        let _ = wait_ready(&mut game);
        game.allow_flight(true);
        game.set_flying(true);
        let pos = game.player().body.pos + glam::DVec3::new(0.0, 12.0, 0.0);
        game.teleport(pos);
        assert!(!game.player().body.on_ground);
        let r = wait_ready(&mut game);
        assert!(r.ready && r.ground_exempt, "flying save hung: {r:?}");

        game.set_flying(false);
        game.player_mut().body.in_liquid = true;
        let rw = game.loading_readiness();
        assert!(rw.ready && rw.ground_exempt, "water save hung: {rw:?}");

        game.player_mut().body.in_liquid = false;
        let ra = game.loading_readiness();
        assert!(ra.ready, "airborne save hung: {ra:?}");
    }
}
