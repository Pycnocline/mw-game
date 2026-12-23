//! 远景与地表共用的单列双层高度包络查询契约。
//!
//! 全部查询零堆分配且不生成完整区块，基础实现与 `v1` 的
//! [`crate::stages::top_of_column`]、[`crate::stages::bed_of_column`] 逐格一致。

use crate::generator::GenCtx;
use crate::stages::{bed_of_column, top_of_column};
use mw_world::BlockId;

/// 单列远景高度包络：描述基础表层、可选 3D 桥跨、深槽/天坑下探提示与水色覆盖。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColumnEnvelope {
    /// 基础表层高度与方块（含水面与冰面，不含树木与植物）。
    pub base_top: (i64, BlockId),
    /// 可选的天生石桥/悬挑跨度：`(底 y, 顶 y, 方块)`。
    pub bridge_span: Option<(i64, i64, BlockId)>,
    /// 可选的远景下探高度提示（仅大型天坑/窄峡等需撕裂粗网格的凹陷设置）。
    pub carve_hint: Option<i64>,
    /// 可选的水色编号覆盖（例如热泉/钙华池）。
    pub water_tone_override: Option<u8>,
}

impl ColumnEnvelope {
    /// 返回基础远景顶面高度与方块。
    pub const fn far_top(&self) -> (i64, BlockId) {
        self.base_top
    }
}

/// 零堆分配地查询 `(x, z)` 列的高度包络。
///
/// 波次 1 基础实现不附加 3D 桥跨或下探提示，与 [`top_of_column`] 完全一致。
pub fn column_envelope(ctx: &GenCtx, x: i64, z: i64) -> ColumnEnvelope {
    ColumnEnvelope {
        base_top: top_of_column(ctx, x, z),
        bridge_span: None,
        carve_hint: None,
        water_tone_override: None,
    }
}

/// 查询 `(x, z)` 列水底或陆地最高实心方块，与 [`bed_of_column`] 一致。
pub fn column_bed(ctx: &GenCtx, x: i64, z: i64) -> (i64, BlockId) {
    bed_of_column(ctx, x, z)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generator::WorldGen;
    use crate::palette::Palette;
    use mw_world::Registry;

    #[test]
    fn envelope_matches_v1_top_and_bed_columns() {
        let mut reg = Registry::new();
        let palette = Palette::register(&mut reg).unwrap();
        let gen = WorldGen::standard(42, palette);
        let ctx = gen.ctx();
        for (x, z) in [(0, 0), (-128, 256), (900, -1300), (-2048, 700), (64, 64)] {
            let env = column_envelope(&ctx, x, z);
            assert_eq!(env.base_top, top_of_column(&ctx, x, z));
            assert_eq!(env.far_top(), top_of_column(&ctx, x, z));
            assert_eq!(env.bridge_span, None);
            assert_eq!(env.carve_hint, None);
            assert_eq!(env.water_tone_override, None);
            assert_eq!(column_bed(&ctx, x, z), bed_of_column(&ctx, x, z));
        }
    }
}
