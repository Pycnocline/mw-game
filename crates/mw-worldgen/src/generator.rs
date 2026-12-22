//! 把各来源与阶段组合成世界生成器。每个阶段在 trait 之后，可单独替换。

use crate::access::{ChunkAccess, Slab};
use crate::cave_flora::CaveFloraStage;
use crate::caves::CaveStage;
use crate::climate::{ClimateSource, LatticeClimate};
use crate::columns::{ColumnCache, Columns};
use crate::decor_stage::DecorStage;
use crate::dispatch::{SerialDispatch, WorkDispatch};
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

/// `seed`、`height` 和 `climate` 要在生成第一个区块之前定好：地表按列缓存，之后再换会混用旧值。
pub struct WorldGen {
    pub seed: i64,
    pub palette: Palette,
    pub height: Box<dyn HeightSource>,
    pub climate: Box<dyn ClimateSource>,
    pub deposits: Box<dyn DepositSource>,
    pub stages: Vec<Box<dyn Stage>>,
    /// 算过的地表，新建时取默认值即可。
    pub columns: ColumnCache,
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
            columns: ColumnCache::default(),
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
        let (height, climate) = (&*self.height, &*self.climate);
        let columns = Columns::new(self.seed, height, climate, &self.columns, pos);
        let ctx = GenCtx {
            height: &columns,
            climate: &columns,
            ..self.ctx()
        };
        for s in &self.stages {
            s.apply(&ctx, &mut slab);
        }
        slab.chunk
    }

    /// 通过宿主派发器生成一批区块，结果与输入顺序一一对应。
    pub fn chunks_with(&self, list: &[ChunkPos], dispatch: &impl WorkDispatch) -> Vec<Chunk> {
        let mut slots: Vec<(ChunkPos, Option<Chunk>)> =
            list.iter().copied().map(|p| (p, None)).collect();
        dispatch.for_each(&mut slots, |(pos, out)| {
            *out = Some(self.chunk(*pos));
        });
        slots
            .into_iter()
            .map(|(_, c)| c.expect("每个位置都已生成"))
            .collect()
    }

    /// 兼容入口：串行生成一批区块（`_threads` 已忽略，并行请用 [`Self::chunks_with`]）。
    pub fn chunks(&self, list: &[ChunkPos], _threads: usize) -> Vec<Chunk> {
        self.chunks_with(list, &SerialDispatch)
    }
}

impl ChunkSource for WorldGen {
    fn generate(&self, pos: ChunkPos) -> Chunk {
        self.chunk(pos)
    }
}
