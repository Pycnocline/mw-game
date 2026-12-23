//! 生成器 `v2` 地下可选方块回退表与 [`CaveMask`] 分发流程契约。
//!
//! 全部方块槽位均为 `Option<BlockId>`，缺失时回退至基础 [`Palette`] 已有方块。

use crate::access::{ChunkAccess, SIZE};
use crate::cave_mask::CaveMask;
use crate::cave_zones::ZoneParams;
use crate::decor::Flora;
use crate::generator::{GenCtx, Stage};
use crate::palette::{BlockId, Palette};

/// 地下 `v2` 可选新方块槽位表（对应 `6a` 中的 8+1 项装饰方块）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CaveBlocksV2 {
    /// 钙华岩（回退：`limestone`）。
    pub travertine: Option<BlockId>,
    /// 玄武岩柱（回退：`cooled_basalt`）。
    pub basalt_column: Option<BlockId>,
    /// 岩盐（回退：`sandstone`）。
    pub halite: Option<BlockId>,
    /// 晶洞外壳（回退：`deep_stone`）。
    pub geode_rind: Option<BlockId>,
    /// 晶簇（回退：`glow_fern`）。
    pub crystal_cluster: Option<BlockId>,
    /// 侧壁菌架（回退：`spore_bulb`）。
    pub fungal_shelf: Option<BlockId>,
    /// 喷口烧结岩（回退：`cooled_basalt`）。
    pub vent_sinter: Option<BlockId>,
    /// 洞穴树根（回退：`log`）。
    pub cave_root: Option<BlockId>,
    /// 红页岩（可选，回退：`sandstone`）。
    pub red_shale: Option<BlockId>,
}

impl CaveBlocksV2 {
    /// 返回钙华岩方块或基础回退值。
    pub fn travertine_or(&self, p: &Palette) -> BlockId {
        self.travertine.unwrap_or(p.decor.limestone)
    }

    /// 返回玄武岩柱方块或基础回退值。
    pub fn basalt_column_or(&self, p: &Palette) -> BlockId {
        self.basalt_column.unwrap_or(p.lava.basalt)
    }

    /// 返回岩盐方块或基础回退值。
    pub fn halite_or(&self, p: &Palette) -> BlockId {
        self.halite.unwrap_or(p.decor.sandstone)
    }

    /// 返回晶洞外壳方块或基础回退值。
    pub fn geode_rind_or(&self, p: &Palette) -> BlockId {
        self.geode_rind.unwrap_or(p.decor.deep_stone)
    }

    /// 返回晶簇方块或基础回退值。
    pub fn crystal_cluster_or(&self, p: &Palette) -> BlockId {
        self.crystal_cluster
            .unwrap_or_else(|| p.decor.flora(Flora::GlowFern))
    }

    /// 返回侧壁菌架方块或基础回退值。
    pub fn fungal_shelf_or(&self, p: &Palette) -> BlockId {
        self.fungal_shelf
            .unwrap_or_else(|| p.decor.flora(Flora::SporeBulb))
    }

    /// 返回喷口烧结岩方块或基础回退值。
    pub fn vent_sinter_or(&self, p: &Palette) -> BlockId {
        self.vent_sinter.unwrap_or(p.lava.basalt)
    }

    /// 返回洞穴树根方块或基础回退值。
    pub fn cave_root_or(&self, p: &Palette) -> BlockId {
        self.cave_root.unwrap_or(p.log)
    }

    /// 返回红页岩方块或基础回退值。
    pub fn red_shale_or(&self, p: &Palette) -> BlockId {
        self.red_shale.unwrap_or(p.decor.sandstone)
    }
}

/// 地下 `v2` 单区块子阶段：共用区块栈内 4 KiB [`CaveMask`] 与地质域参数。
pub trait CavePass: Send + Sync {
    /// 子阶段名称。
    fn name(&self) -> &'static str;

    /// 在指定区块上按顺序执行子阶段并读写共享 `mask`。
    fn apply_pass(
        &self,
        ctx: &GenCtx,
        zone: ZoneParams,
        blocks: &CaveBlocksV2,
        mask: &mut CaveMask,
        chunk: &mut dyn ChunkAccess,
    );
}

/// 串联多个 [`CavePass`] 的 `v2` 地下阶段序列实现。
pub struct CavePipelineV2 {
    /// 可选新方块槽位表。
    pub blocks: CaveBlocksV2,
    /// 按执行顺序排列的子阶段列表。
    pub passes: Vec<Box<dyn CavePass>>,
}

impl CavePipelineV2 {
    /// 创建带指定可选方块表的空阶段序列。
    pub fn new(blocks: CaveBlocksV2) -> Self {
        Self {
            blocks,
            passes: Vec::new(),
        }
    }

    /// 追加一个子阶段并返回更新后的阶段序列。
    pub fn with_pass(mut self, pass: Box<dyn CavePass>) -> Self {
        self.passes.push(pass);
        self
    }

    /// 在单个区块上按序执行全部子阶段并返回最终栈内 [`CaveMask`]。
    pub fn run_passes(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) -> CaveMask {
        let (ox, _, oz) = chunk.origin();
        let zone = ZoneParams::sample(ctx.seed, ox + SIZE / 2, oz + SIZE / 2);
        let mut mask = CaveMask::empty();
        for pass in &self.passes {
            pass.apply_pass(ctx, zone, &self.blocks, &mut mask, chunk);
        }
        mask
    }
}

impl Stage for CavePipelineV2 {
    fn name(&self) -> &'static str {
        "cave-v2"
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let _ = self.run_passes(ctx, chunk);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::access::Slab;
    use crate::cave_mask::CaveKind;
    use crate::generator::WorldGen;
    use mw_world::{ChunkPos, Registry, AIR};

    struct MarkPass;

    impl CavePass for MarkPass {
        fn name(&self) -> &'static str {
            "mark"
        }

        fn apply_pass(
            &self,
            _ctx: &GenCtx,
            _zone: ZoneParams,
            _blocks: &CaveBlocksV2,
            mask: &mut CaveMask,
            _chunk: &mut dyn ChunkAccess,
        ) {
            mask.set_kind_if_higher(2, 3, 4, CaveKind::SpineEdge);
        }
    }

    #[test]
    fn fallback_blocks_and_pipeline_work_with_all_none() {
        let mut reg = Registry::new();
        let palette = Palette::register(&mut reg).unwrap();
        let empty = CaveBlocksV2::default();
        assert_eq!(empty.travertine_or(&palette), palette.decor.limestone);
        assert_eq!(empty.basalt_column_or(&palette), palette.lava.basalt);
        assert_eq!(empty.halite_or(&palette), palette.decor.sandstone);
        assert_eq!(empty.geode_rind_or(&palette), palette.decor.deep_stone);
        assert_eq!(
            empty.crystal_cluster_or(&palette),
            palette.decor.flora(Flora::GlowFern)
        );
        assert_eq!(
            empty.fungal_shelf_or(&palette),
            palette.decor.flora(Flora::SporeBulb)
        );
        assert_eq!(empty.vent_sinter_or(&palette), palette.lava.basalt);
        assert_eq!(empty.cave_root_or(&palette), palette.log);
        assert_eq!(empty.red_shale_or(&palette), palette.decor.sandstone);

        let custom = CaveBlocksV2 {
            travertine: Some(palette.stone),
            ..CaveBlocksV2::default()
        };
        assert_eq!(custom.travertine_or(&palette), palette.stone);

        let gen = WorldGen::standard(7, palette);
        let pipe = CavePipelineV2::new(empty).with_pass(Box::new(MarkPass));
        let mut slab = Slab::new(ChunkPos::new(0, 1, 0), AIR);
        let mask = pipe.run_passes(&gen.ctx(), &mut slab);
        assert_eq!(mask.kind(2, 3, 4), CaveKind::SpineEdge);
        assert_eq!(pipe.name(), "cave-v2");
    }
}
