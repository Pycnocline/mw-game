//! 试验地块维度的格布局、螺旋分配与生成阶段。生成器不读任何分配状态：整格都是空壳，
//! 地层由玩家首次进入后经编辑写入。

use crate::world_pocket_plots::{plot_block_at, PlotBlock, PLOT_SIZE};
use mw_world::BlockId;
use mw_worldgen::{access::SIZE, ChunkAccess, GenCtx, Palette, Stage, WorldGen};

/// 格距（格）。待平衡。
pub const PLOT_CELL: i64 = 128;
/// 可用空间最小角在格内的水平偏移。
pub const PLOT_OFFSET: i64 = 32;
/// 可用空间最低一层的高度。
pub const PLOT_BASE_Y: i64 = 64;
/// 格坐标范围为 `-PLOT_HALF .. PLOT_HALF`（不含上端）。待平衡。
pub const PLOT_HALF: i64 = 128;
/// 地块总数上限，与 `mw-gates` 的分配记录一致。
pub const PLOT_CAPACITY: u32 = 65_536;

fn in_range(c: i64) -> bool {
    (-PLOT_HALF..PLOT_HALF).contains(&c)
}

/// 格 `(i, j)` 可用空间的最小角；超出范围返回 `None`。
pub fn plot_min(i: i64, j: i64) -> Option<[i64; 3]> {
    (in_range(i) && in_range(j)).then(|| {
        [
            i * PLOT_CELL + PLOT_OFFSET,
            PLOT_BASE_Y,
            j * PLOT_CELL + PLOT_OFFSET,
        ]
    })
}

/// 分配序号 `n` 对应的格：从 `(0, 0)` 起绕方形螺旋向外，前 [`PLOT_CAPACITY`] 个恰好铺满整个范围。
pub fn spiral_cell(n: u32) -> Option<(i64, i64)> {
    if n >= PLOT_CAPACITY {
        return None;
    }
    if n == 0 {
        return Some((0, 0));
    }
    let n = i64::from(n);
    // 第 r 圈是序号 (2r-1)² .. (2r+1)²-1，共 8r 个，每边 2r 个。
    let r = (n.isqrt() + 1) / 2;
    let k = n - (2 * r - 1) * (2 * r - 1);
    let (side, step) = (k / (2 * r), k % (2 * r));
    let (x, z) = match side {
        0 => (r, step + 1 - r),
        1 => (r - 1 - step, r),
        2 => (-r, r - 1 - step),
        _ => (step + 1 - r, -r),
    };
    // 取中心对称，使偶数边长的整块范围是 -128..=127。
    Some((-x, -z))
}

/// 方块位置属于哪个地块的什么部分；不在任何地块的外壳或空间内返回 `None`。
pub fn plot_layout_block(pos: [i64; 3]) -> Option<PlotBlock> {
    let min = plot_min(pos[0].div_euclid(PLOT_CELL), pos[2].div_euclid(PLOT_CELL))?;
    plot_block_at(min, 0, pos)
}

/// 阶段写入的两种方块。
#[derive(Clone, Copy, Debug)]
pub struct PlotBlocks {
    /// 不可破坏边界。
    pub boundary: BlockId,
    /// 空地块底面标记。
    pub void_fill: BlockId,
}

/// 试验地块生成阶段。
#[derive(Clone, Copy, Debug)]
pub struct PlotStage {
    /// 方块编号。
    pub blocks: PlotBlocks,
}

impl Stage for PlotStage {
    fn name(&self) -> &'static str {
        "pocket-plots"
    }

    fn apply(&self, _: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        let ys = oy.max(PLOT_BASE_Y - 1)..=(oy + SIZE - 1).min(PLOT_BASE_Y + PLOT_SIZE);
        for y in ys {
            for z in oz..oz + SIZE {
                for x in ox..ox + SIZE {
                    let id = match plot_layout_block([x, y, z]) {
                        Some(PlotBlock::Boundary) => self.blocks.boundary,
                        Some(PlotBlock::VoidFill) => self.blocks.void_fill,
                        _ => continue,
                    };
                    chunk.set(x, y, z, id);
                }
            }
        }
    }
}

/// 只含地块阶段的生成器，没有地形、矿床和树木。
pub fn plot_worldgen(seed: i64, palette: Palette, stage: PlotStage) -> WorldGen {
    let mut world = WorldGen::standard(seed, palette);
    world.stages = vec![Box::new(stage)];
    world
}
