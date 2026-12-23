//! 本局的调度资源。世界生成器借用宿主的并行原语，不需要依赖运行时。

use crate::game::VoxelGame;
use crate::pack::PackConfig;
use mw_runtime::profile::WorldProfile;
use mw_runtime::{Par, ThreadBudget, WorldWorkers};
use mw_sandbox::opening::{NEAR_ORES, STARTER_ORES};
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use mw_worldgen::guarantee::{GuaranteePreset, NearOre};
use mw_worldgen::StarterOre;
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

pub(crate) fn generate_preset(
    seed: i64,
    palette: Palette,
    workers: &WorldWorkers,
    preset: &str,
) -> Result<NewWorld, String> {
    match preset {
        mw_worldgen::FLAT_PRESET => Ok(flat(seed, palette)),
        #[cfg(feature = "factory")]
        crate::EXPEDITION_PRESET => Ok(flat(seed, palette)),
        mw_worldgen::versioning::DEFAULT_PRESET => generate(seed, palette, workers),
        other => mw_worldgen::Vista::from_preset(other)
            .map(|v| vista(v, seed, palette))
            .ok_or_else(|| format!("不支持的世界生成器预设：{other}")),
    }
}

/// 光影验收景观，出生在机位上。
fn vista(vista: mw_worldgen::Vista, seed: i64, palette: Palette) -> NewWorld {
    NewWorld {
        gen: vista.generator(seed, palette),
        spawn: mw_worldgen::Spawn {
            index: 0,
            candidate: (0, 0),
            x: 0,
            y: vista.ground(0, 0),
            z: 0,
        },
        overrides: Vec::new(),
    }
}

fn flat(seed: i64, palette: Palette) -> NewWorld {
    NewWorld {
        gen: mw_worldgen::WorldGen::flat(seed, palette),
        spawn: mw_worldgen::Spawn {
            index: 0,
            candidate: (0, 0),
            x: 0,
            y: mw_worldgen::FLAT_SURFACE,
            z: 0,
        },
        overrides: Vec::new(),
    }
}

fn generate(seed: i64, palette: Palette, workers: &WorldWorkers) -> Result<NewWorld, String> {
    // 区块流还未启动，借用本局模拟池检查候选，按候选序号选取首个合格结果。
    let search = |near_ores| {
        new_world_with(
            seed,
            palette.clone(),
            &SpawnPreset::default(),
            &GuaranteePreset {
                near_ores,
                starter_ores: STARTER_ORES
                    .map(|(block, distance)| StarterOre {
                        block: block.to_owned(),
                        distance,
                    })
                    .to_vec(),
                ..GuaranteePreset::default()
            },
            workers.budget().sim.min(workers.budget().chunks),
            &Dispatch(workers.par()),
        )
    };
    let near = NEAR_ORES.map(|(block, radius)| NearOre {
        block: block.to_owned(),
        radius,
    });
    // 个别种子附近凑不齐这些矿：从表头起逐项放宽，最后只查平地、水和露头，不能因此开不了世界。
    (1..=near.len())
        .fold(search(near.to_vec()), |found, skip| {
            found.or_else(|_| search(near[skip..].to_vec()))
        })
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

    /// 同 [`Self::open_with_packs`]，新世界使用名为 `preset` 的生成器预设（见
    /// [`mw_worldgen::FLAT_PRESET`]）；已有存档以存档钉选的预设为准。
    pub fn open_with_preset(
        models: &Models,
        save_dir: Option<PathBuf>,
        seed: i64,
        cfg: StreamConfig,
        profile: WorldProfile,
        packs: PackConfig,
        preset: &str,
    ) -> Result<Self, String> {
        let budget = serial_budget(cfg.threads);
        Self::open_with_preset_and_budget(
            models, save_dir, seed, cfg, profile, packs, budget, preset,
        )
    }

    /// 同 [`Self::open_with_preset`]，另指定本次会话的线程预算。
    #[allow(clippy::too_many_arguments)]
    pub fn open_with_preset_and_budget(
        models: &Models,
        save_dir: Option<PathBuf>,
        seed: i64,
        cfg: StreamConfig,
        profile: WorldProfile,
        packs: PackConfig,
        budget: ThreadBudget,
        preset: &str,
    ) -> Result<Self, String> {
        let policy = mw_runtime::MissingPackPolicy::KeepDormant;
        let selection = Some((packs, policy));
        Self::open_configured(
            models, save_dir, seed, cfg, profile, selection, budget, preset,
        )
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
        let preset = mw_worldgen::versioning::DEFAULT_PRESET;
        Self::open_configured(models, save_dir, seed, cfg, profile, None, budget, preset)
    }

    /// 本地工场的有效线程数。独立设备页可并行，不改变世界分区模式。
    #[cfg(feature = "factory")]
    pub fn industry_threads(&self) -> usize {
        self.industry_pool
            .as_ref()
            .map_or(1, mw_runtime::SimPool::threads)
    }

    /// 本次会话实际生效的线程预算。流式线程创建受限时，显示已启动的数量。
    pub fn thread_budget(&self) -> ThreadBudget {
        ThreadBudget {
            chunks: self.dim.streamer.worker_threads(),
            ..self.workers.budget()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_world::{ChunkPos, Registry};
    use mw_worldgen::digest;

    #[test]
    fn spawn_guarantees_and_chunk_order_match_serial_generation() {
        let palette = || Palette::register(&mut Registry::new()).unwrap();
        let seed = 2;
        let workers = WorldWorkers::new(
            &WorldProfile::test(),
            ThreadBudget {
                sim: 1,
                chunks: 1,
                reserved: 1,
            },
        )
        .unwrap();
        let baseline = generate(seed, palette(), &workers).unwrap();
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
