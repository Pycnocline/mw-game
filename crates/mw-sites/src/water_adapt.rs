//! 水位适配：浅岸码头栈道与桥梁/高架桥桥墩落底及通航净空解算。

use crate::compile::ChunkOp;
use crate::ir::Pass;
use crate::metrics::Dir4;
use crate::palette::BlockPalette;
use mw_world::BlockId;
use mw_worldgen::terrain::{HeightSource, SEA_LEVEL};

/// 浅岸码头栈道默认基准高度（`SEA_LEVEL + 1`）。
pub const DOCK_DECK_Y: i64 = SEA_LEVEL + 1;
/// 通航水域桥腹最小净空高度（`SEA_LEVEL + 2`）。
pub const NAVIGABLE_SOFFIT_Y: i64 = SEA_LEVEL + 2;

/// 为浅岸码头栈道生成固定于 `SEA_LEVEL + 1`（或 `+ 2`）的甲板与落底桥墩。
#[allow(clippy::too_many_arguments)]
pub fn build_dock_ops(
    seed: i64,
    x0: i64,
    z0: i64,
    dir: Dir4,
    length: i64,
    raised: bool,
    height: &dyn HeightSource,
    palette: &BlockPalette,
) -> Vec<ChunkOp> {
    let deck_y = if raised {
        NAVIGABLE_SOFFIT_Y
    } else {
        DOCK_DECK_Y
    };
    let (dx, dz) = match dir {
        Dir4::North => (0, -1),
        Dir4::South => (0, 1),
        Dir4::West => (-1, 0),
        Dir4::East => (1, 0),
    };
    let mut ops = Vec::new();
    for t in 0..length.max(1) {
        let (x, z) = (x0 + dx * t, z0 + dz * t);
        ops.push(ChunkOp {
            pass: Pass::Foundation,
            world: [x, deck_y, z],
            block: palette.planks,
        });
        if t == 0 || t == length - 1 || t % 4 == 0 {
            let bed = (height.surface(seed, x, z) - 1).max(1);
            for y in bed..deck_y {
                ops.push(ChunkOp {
                    pass: Pass::Foundation,
                    world: [x, y, z],
                    block: palette.env.deep_stone,
                });
            }
        }
    }
    ops
}

/// 桥梁与高架桥参数规格。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BridgeSpec {
    /// 起点水平坐标 `[x, z]`。
    pub start_xz: [i64; 2],
    /// 终点水平坐标 `[x, z]`。
    pub end_xz: [i64; 2],
    /// 期望桥面高度。
    pub deck_y: i64,
    /// 桥宽（格）。
    pub width: u8,
    /// 桥墩间距（自动夹紧至 `[4, 6]`）。
    pub pier_spacing: u8,
    /// 是否为通航水域桥梁（启用后保证拱腹净空 >= `SEA_LEVEL + 2`）。
    pub navigable: bool,
}

/// 桥梁力学解算结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BridgeLayout {
    /// 实际桥面高度。
    pub deck_y: i64,
    /// 桥底拱腹净空高度。
    pub soffit_y: i64,
    /// 桥墩柱列表：`([x, z], 触底 y)`。
    pub pier_columns: Vec<([i64; 2], i64)>,
}

/// 按 `HeightSource::surface` 解算桥墩落底与通航净空并生成方块写入操作。
pub fn bridge_ops(
    spec: &BridgeSpec,
    seed: i64,
    height: &dyn HeightSource,
    deck_block: BlockId,
    pier_block: BlockId,
) -> (BridgeLayout, Vec<ChunkOp>) {
    let (dx, dz) = (
        spec.end_xz[0] - spec.start_xz[0],
        spec.end_xz[1] - spec.start_xz[1],
    );
    let len = dx.abs().max(dz.abs());
    let spacing = i64::from(spec.pier_spacing.clamp(4, 6));
    let hw = i64::from(spec.width.max(1)) / 2;
    let interp = |t: i64| -> (i64, i64) {
        if len <= 0 {
            (spec.start_xz[0], spec.start_xz[1])
        } else {
            (
                spec.start_xz[0] + (i128::from(dx) * i128::from(t) / i128::from(len)) as i64,
                spec.start_xz[1] + (i128::from(dz) * i128::from(t) / i128::from(len)) as i64,
            )
        }
    };
    let crosses_water = (0..=len).any(|t| {
        let (x, z) = interp(t);
        height.surface(seed, x, z) < SEA_LEVEL
    });
    let min_soffit = if spec.navigable && crosses_water {
        NAVIGABLE_SOFFIT_Y
    } else {
        i64::MIN
    };
    let soffit_y = (spec.deck_y - 1).max(min_soffit);
    let deck_y = soffit_y + 1;
    let (mut pier_columns, mut ops) = (Vec::new(), Vec::new());
    for t in 0..=len {
        let (x, z) = interp(t);
        let is_pier = t == 0 || t == len || t % spacing == 0;
        for w in -hw..=hw {
            let (px, pz) = if dx.abs() >= dz.abs() {
                (x, z + w)
            } else {
                (x + w, z)
            };
            ops.push(ChunkOp {
                pass: Pass::Shell,
                world: [px, deck_y, pz],
                block: deck_block,
            });
            if is_pier && (w == -hw || w == hw || hw == 0) {
                let surf = height.surface(seed, px, pz);
                let base_y = if surf < SEA_LEVEL { surf - 1 } else { surf }.max(1);
                pier_columns.push(([px, pz], base_y));
                for y in base_y..deck_y {
                    ops.push(ChunkOp {
                        pass: Pass::Foundation,
                        world: [px, y, pz],
                        block: pier_block,
                    });
                }
            }
        }
    }
    (
        BridgeLayout {
            deck_y,
            soffit_y,
            pier_columns,
        },
        ops,
    )
}
