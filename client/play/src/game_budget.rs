//! 本局的调度资源。世界生成器借用宿主的并行原语，不需要依赖运行时。

use crate::game::VoxelGame;
use crate::pack::PackConfig;
use mw_runtime::profile::WorldProfile;
use mw_runtime::{Par, ThreadBudget, WorldWorkers};
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use mw_worldgen::{new_world_with, NewWorld, Palette, SpawnPreset, WorkDispatch};
use std::path::PathBuf;

pub(crate) fn serial_budget(chunks: usize) -> ThreadBudget {
    ThreadBudget {
        sim: 1,
        chunks,
        reserved: 1,
    }
}

struct Dispatch<'a>(Par<'a>);

impl WorkDispatch for Dispatch<'_> {
    fn for_each<T: Send>(&self, items: &mut [T], f: impl Fn(&mut T) + Sync + Send) {
        self.0.each(items, f);
    }
}

pub(crate) fn generate(
    seed: i64,
    palette: Palette,
    workers: &WorldWorkers,
) -> Result<NewWorld, String> {
    // 区块流还未启动，借用本局模拟池检查候选，按候选序号选取首个合格结果。
    new_world_with(
        seed,
        palette,
        &SpawnPreset::default(),
        &Default::default(),
        workers.budget().sim.min(workers.budget().chunks),
        &Dispatch(workers.par()),
    )
    .map_err(|e| format!("找不到合适的出生点（试了 {} 个候选）", e.candidates))
}

impl VoxelGame {
    /// 显式指定要启用的内置玩法包开关与额外玩法包。未指定预算时沿用单线程模拟。
    pub fn open_with_packs(
        models: &Models,
        save_dir: Option<PathBuf>,
        seed: i64,
        cfg: StreamConfig,
        profile: WorldProfile,
        packs: PackConfig,
    ) -> Result<Self, String> {
        let budget = serial_budget(cfg.threads);
        Self::open_with_packs_and_budget(models, save_dir, seed, cfg, profile, packs, budget)
    }

    /// 同 [`Self::open_profile`]，另指定本次会话的线程预算（稳定世界会强制 `sim = 1`）。
    pub fn open_profile_with_budget(
        models: &Models,
        save_dir: Option<PathBuf>,
        seed: i64,
        cfg: StreamConfig,
        profile: WorldProfile,
        budget: ThreadBudget,
    ) -> Result<Self, String> {
        Self::open_with_packs_and_budget(
            models,
            save_dir,
            seed,
            cfg,
            profile,
            PackConfig::default(),
            budget,
        )
    }

    /// 本次会话实际生效的线程预算。流式线程创建受限时，显示已启动的数量。
    pub fn thread_budget(&self) -> ThreadBudget {
        ThreadBudget {
            chunks: self.streamer.worker_threads(),
            ..self.workers.budget()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_world::{ChunkPos, Registry};
    use mw_worldgen::{digest, new_world};

    #[test]
    fn spawn_guarantees_and_chunk_order_match_serial_generation() {
        let palette = || Palette::register(&mut Registry::new()).unwrap();
        let seed = 2;
        let baseline = new_world(
            seed,
            palette(),
            &SpawnPreset::default(),
            &Default::default(),
        )
        .unwrap();
        assert!(!baseline.overrides.is_empty());
        let positions = [
            ChunkPos::new(-3, 4, -3),
            ChunkPos::new(1, -2, 0),
            ChunkPos::new(0, 4, 0),
            ChunkPos::new(-3, 4, -3),
        ];
        let expected = positions.map(|pos| digest(&baseline.gen.chunk(pos)));
        for sim in [1, 2, 4, 8] {
            let workers = WorldWorkers::new(
                &WorldProfile::test(),
                ThreadBudget {
                    sim,
                    chunks: sim,
                    reserved: 1,
                },
            )
            .unwrap();
            let got = generate(seed, palette(), &workers).unwrap();
            assert_eq!(got.spawn, baseline.spawn);
            assert_eq!(got.overrides, baseline.overrides);
            let chunks = got.gen.chunks_with(&positions, &Dispatch(workers.par()));
            assert_eq!(chunks.iter().map(digest).collect::<Vec<_>>(), expected);
        }
    }
}
