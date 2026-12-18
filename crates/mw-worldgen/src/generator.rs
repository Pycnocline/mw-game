//! 把各来源与阶段组合成世界生成器。每个阶段在 trait 之后，可单独替换。

use crate::access::{ChunkAccess, Slab};
use crate::cave_flora::CaveFloraStage;
use crate::caves::CaveStage;
use crate::climate::{ClimateSource, LatticeClimate};
use crate::decor_stage::DecorStage;
use crate::ores::{DepositSource, ScatteredDeposits};
use crate::palette::Palette;
use crate::rare_ore::RareOreStage;
use crate::scatter::ScatterStage;
use crate::specialty::SpecialtyStage;
use crate::stages::{OreStage, TerrainStage};
use crate::terrain::{HeightSource, LayeredTerrain};
use crate::trees::TreeStage;
use mw_world::{Chunk, ChunkPos, ChunkSource, AIR};

/// 阶段只读的生成环境。
pub struct GenCtx<'a> {
    pub seed: i64,
    pub palette: &'a Palette,
    pub height: &'a dyn HeightSource,
    pub climate: &'a dyn ClimateSource,
    pub deposits: &'a dyn DepositSource,
}

/// 生成阶段：只能读环境和写当前区块，必须是坐标的纯函数。
pub trait Stage: Send + Sync {
    fn name(&self) -> &'static str;
    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess);
}

pub struct WorldGen {
    pub seed: i64,
    pub palette: Palette,
    pub height: Box<dyn HeightSource>,
    pub climate: Box<dyn ClimateSource>,
    pub deposits: Box<dyn DepositSource>,
    pub stages: Vec<Box<dyn Stage>>,
}

impl WorldGen {
    /// 默认预设：地形、洞穴、矿床、树木，按此顺序。
    pub fn standard(seed: i64, palette: Palette) -> Self {
        let deposits = ScatteredDeposits::native_default(&palette);
        WorldGen {
            seed,
            palette,
            height: Box::new(LayeredTerrain::default()),
            climate: Box::new(LatticeClimate::default()),
            deposits: Box::new(deposits),
            stages: vec![
                Box::new(TerrainStage),
                Box::new(CaveStage::default()),
                Box::new(crate::lava::LavaStage),
                Box::new(OreStage),
                Box::new(ScatterStage::default()),
                Box::new(RareOreStage::default()),
                Box::new(TreeStage),
                Box::new(crate::fluid_markers::FluidMarkerStage),
                Box::new(DecorStage),
                Box::new(CaveFloraStage::default()),
                Box::new(SpecialtyStage),
                Box::new(crate::support::SupportStage),
            ],
        }
    }

    pub fn ctx(&self) -> GenCtx<'_> {
        GenCtx {
            seed: self.seed,
            palette: &self.palette,
            height: &*self.height,
            climate: &*self.climate,
            deposits: &*self.deposits,
        }
    }

    /// 在名为 `after` 的阶段之后插入新阶段；找不到时放到最后。
    pub fn insert_after(&mut self, after: &str, stage: Box<dyn Stage>) {
        let at = self
            .stages
            .iter()
            .position(|s| s.name() == after)
            .map_or(self.stages.len(), |i| i + 1);
        self.stages.insert(at, stage);
    }

    pub fn stage_names(&self) -> Vec<&'static str> {
        self.stages.iter().map(|s| s.name()).collect()
    }

    /// 生成一个区块。
    pub fn chunk(&self, pos: ChunkPos) -> Chunk {
        let mut slab = Slab::new(pos, AIR);
        let ctx = self.ctx();
        for s in &self.stages {
            s.apply(&ctx, &mut slab);
        }
        slab.chunk
    }

    /// 用若干线程生成一批区块，结果与输入顺序一一对应。
    pub fn chunks(&self, list: &[ChunkPos], threads: usize) -> Vec<Chunk> {
        let threads = threads.clamp(1, list.len().max(1));
        let mut out: Vec<Option<Chunk>> = (0..list.len()).map(|_| None).collect();
        std::thread::scope(|sc| {
            let parts: Vec<_> = (0..threads)
                .map(|t| {
                    sc.spawn(move || {
                        (t..list.len())
                            .step_by(threads)
                            .map(|i| (i, self.chunk(list[i])))
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            for p in parts {
                for (i, c) in p.join().expect("生成线程不应 panic") {
                    out[i] = Some(c);
                }
            }
        });
        out.into_iter()
            .map(|c| c.expect("每个位置都已生成"))
            .collect()
    }
}

impl ChunkSource for WorldGen {
    fn generate(&self, pos: ChunkPos) -> Chunk {
        self.chunk(pos)
    }
}
