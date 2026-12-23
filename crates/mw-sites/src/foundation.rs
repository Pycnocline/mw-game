//! 四档坡度自适应地基、受控岩拱开挖与入口斜坡喉道。
//!
//! 依据足迹高差 `Δh = max_h - min_h`、水域千分比与生态自动挑选地基策略；
//! 码头与桥梁水位适配见 [`crate::water_adapt`]。

use crate::compile::ChunkOp;
use crate::ir::Pass;
use crate::metrics::Dir4;
use crate::palette::BlockPalette;
pub use crate::water_adapt::{
    bridge_ops, build_dock_ops, BridgeLayout, BridgeSpec, DOCK_DECK_Y, NAVIGABLE_SOFFIT_Y,
};
use mw_world::BlockId;
use mw_worldgen::biome::Biome;
use mw_worldgen::hash::{below, hash3_versioned};
use mw_worldgen::terrain::{HeightSource, SEA_LEVEL};

/// 四档坡度自适应地基策略。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FoundationPolicy {
    /// 平地贴地勒脚（`Δh <= 1` 且陆地）。
    SlabOnGrade,
    /// 缓坡实心挡土裙边（`2 <= Δh <= 4` 且陆地）。
    RetainingTerrace,
    /// 陡坡或水上/沼泽架空支柱（`Δh >= 5` 或水上/沼泽）。
    StiltsAndPiers,
    /// 陡坡洞穴/冻原/山村半穴居切山台地。
    HillsideDugout,
}

impl FoundationPolicy {
    /// 根据高差、水域千分比、生态及是否贴山/地下选取地基策略。
    pub fn select(delta_h: i64, water_permille: u16, biome: Biome, hillside: bool) -> Self {
        let mountain = matches!(biome, Biome::Tundra | Biome::SnowRidge | Biome::Highland);
        if hillside || (mountain && delta_h >= 5 && water_permille == 0) {
            return Self::HillsideDugout;
        }
        if delta_h >= 5 || water_permille > 0 || matches!(biome, Biome::Wetland | Biome::Riverbank)
        {
            return Self::StiltsAndPiers;
        }
        if (2..=4).contains(&delta_h) {
            return Self::RetainingTerrace;
        }
        Self::SlabOnGrade
    }
}

/// 采样水平矩形 `[min_x..=max_x, min_z..=max_z]` 的 `(min_h, max_h, Δh, water_permille)`。
pub fn footprint_relief(
    seed: i64,
    height: &dyn HeightSource,
    min_x: i64,
    min_z: i64,
    max_x: i64,
    max_z: i64,
) -> (i64, i64, i64, u16) {
    let (mut min_h, mut max_h, mut total, mut water) = (i64::MAX, i64::MIN, 0u64, 0u64);
    for z in min_z..=max_z {
        for x in min_x..=max_x {
            let h = height.surface(seed, x, z);
            min_h = min_h.min(h);
            max_h = max_h.max(h);
            total += 1;
            if h < SEA_LEVEL {
                water += 1;
            }
        }
    }
    let permille = if total == 0 {
        0
    } else {
        (water * 1000 / total) as u16
    };
    (min_h, max_h, max_h - min_h, permille)
}

/// 判断坐标是否位于任意火源半径 2 格内（欧氏距离平方 `<= 4`）。
pub fn near_fire(pos: [i64; 3], fire_sources: &[[i64; 3]]) -> bool {
    fire_sources.iter().any(|f| {
        let dx = i128::from(pos[0]) - i128::from(f[0]);
        let dy = i128::from(pos[1]) - i128::from(f[1]);
        let dz = i128::from(pos[2]) - i128::from(f[2]);
        dx * dx + dy * dy + dz * dz <= 4
    })
}

/// 为指定足迹生成 Pass B 地基/挡土墙/支柱与冷水面桥墩积雪操作。
#[allow(clippy::too_many_arguments)]
pub fn build_foundation_ops(
    seed: i64,
    policy: FoundationPolicy,
    biome: Biome,
    footprint: [i64; 4],
    floor_y: i64,
    height: &dyn HeightSource,
    palette: &BlockPalette,
    fire_sources: &[[i64; 3]],
) -> Vec<ChunkOp> {
    let [x0, z0, x1, z1] = footprint;
    let theme = palette.theme(biome);
    let stone_base = if biome == Biome::Tundra {
        palette.env.deep_stone
    } else {
        theme.wall_accent
    };
    let pier_mat = if biome == Biome::Tundra {
        palette.env.deep_stone
    } else {
        theme.pillar
    };
    let mut ops = Vec::new();
    let drop_col = |ops: &mut Vec<ChunkOp>, x: i64, z: i64, block: BlockId, top_y: i64| {
        let surf = height.surface(seed, x, z);
        let bottom = if surf < SEA_LEVEL { surf - 1 } else { surf }.max(1);
        for y in bottom..top_y {
            ops.push(ChunkOp {
                pass: Pass::Foundation,
                world: [x, y, z],
                block,
            });
        }
        if biome == Biome::Tundra && surf < SEA_LEVEL && !near_fire([x, top_y, z], fire_sources) {
            ops.push(ChunkOp {
                pass: Pass::Weathering,
                world: [x, top_y, z],
                block: palette.snow_layer,
            });
        }
    };
    for z in z0..=z1 {
        for x in x0..=x1 {
            let edge = x == x0 || x == x1 || z == z0 || z == z1;
            let corner = (x == x0 || x == x1) && (z == z0 || z == z1);
            match policy {
                FoundationPolicy::SlabOnGrade
                    if edge || ((x - x0) % 2 == 0 && (z - z0) % 2 == 0) =>
                {
                    drop_col(&mut ops, x, z, stone_base, floor_y);
                }
                FoundationPolicy::RetainingTerrace => {
                    drop_col(&mut ops, x, z, stone_base, floor_y);
                }
                FoundationPolicy::StiltsAndPiers
                    if corner || (edge && ((x - x0) % 4 == 0 || (z - z0) % 4 == 0)) =>
                {
                    drop_col(&mut ops, x, z, pier_mat, floor_y);
                }
                FoundationPolicy::HillsideDugout if z <= (z0 + z1) / 2 => {
                    drop_col(&mut ops, x, z, stone_base, floor_y);
                    if z == z0 || x == x0 || x == x1 {
                        for y in floor_y..=(floor_y + 3).min(254) {
                            ops.push(ChunkOp {
                                pass: Pass::Foundation,
                                world: [x, y, z],
                                block: stone_base,
                            });
                        }
                    }
                }
                FoundationPolicy::HillsideDugout if corner || (edge && (x - x0) % 4 == 0) => {
                    drop_col(&mut ops, x, z, pier_mat, floor_y);
                }
                _ => {}
            }
        }
    }
    ops
}

/// 受控岩拱开挖体：内部削角成八角/拱顶，外壳 1–2 格混入本地岩层过渡。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CarveVolume {
    /// 包围盒最小角 `[x, y, z]`（含）。
    pub min: [i64; 3],
    /// 包围盒最大角 `[x, y, z]`（含）。
    pub max: [i64; 3],
    /// 过渡壳厚度（自动夹紧至 `1..=2`）。
    pub blend_shell: u8,
    /// 是否将顶部削角为拱顶/八角形。
    pub arch_top: bool,
}

impl CarveVolume {
    /// 生成岩拱开挖与外壳岩层混合操作。
    pub fn rasterize(&self, seed: i64, biome: Biome, palette: &BlockPalette) -> Vec<ChunkOp> {
        let shell = i64::from(self.blend_shell.clamp(1, 2));
        let ([x0, y0, z0], [x1, y1, z1]) = (self.min, self.max);
        let mut ops = Vec::new();
        for y in (y0 - shell).max(1)..=(y1 + shell).min(254) {
            for z in (z0 - shell)..=(z1 + shell) {
                for x in (x0 - shell)..=(x1 + shell) {
                    let dx = (x0 - x).max(0).max(x - x1);
                    let dy = (y0 - y).max(0).max(y - y1);
                    let dz = (z0 - z).max(0).max(z - z1);
                    let dist = dx.max(dy).max(dz);
                    if dist == 0 {
                        let chamfer =
                            self.arch_top && y == y1 && (x == x0 || x == x1 || z == z0 || z == z1);
                        let h = hash3_versioned(1, seed, 0x4352, x, y, z);
                        let block = if chamfer {
                            palette.env.local_rock(biome, h)
                        } else {
                            palette.air
                        };
                        ops.push(ChunkOp {
                            pass: Pass::Excavate,
                            world: [x, y, z],
                            block,
                        });
                    } else if dist <= shell {
                        let h = hash3_versioned(1, seed, 0x4353, x, y, z);
                        if below(h, 100) < 70 {
                            ops.push(ChunkOp {
                                pass: Pass::Excavate,
                                world: [x, y, z],
                                block: palette.env.local_rock(biome, h),
                            });
                        }
                    }
                }
            }
        }
        ops
    }
}

/// 生成从地下入口沿 `dir` 向外切出的石阶喉道，落点高度精确等于 `HeightSource::surface`。
#[allow(clippy::too_many_arguments)]
pub fn build_entrance_throat(
    seed: i64,
    start: [i64; 3],
    dir: Dir4,
    height: &dyn HeightSource,
    step_block: BlockId,
    air: BlockId,
    max_len: i64,
) -> (Option<[i64; 3]>, Vec<ChunkOp>) {
    let (dx, dz) = match dir {
        Dir4::North => (0, -1),
        Dir4::South => (0, 1),
        Dir4::West => (-1, 0),
        Dir4::East => (1, 0),
    };
    let (mut x, mut y, mut z) = (start[0], start[1], start[2]);
    let mut ops = Vec::new();
    for _ in 0..max_len.max(1) {
        x += dx;
        z += dz;
        let surf = height.surface(seed, x, z);
        if y < surf {
            y += 1;
        } else if y > surf {
            y -= 1;
        }
        ops.push(ChunkOp {
            pass: Pass::Foundation,
            world: [x, y, z],
            block: step_block,
        });
        for hy in 1..=3 {
            if (1..255).contains(&(y + hy)) {
                ops.push(ChunkOp {
                    pass: Pass::Excavate,
                    world: [x, y + hy, z],
                    block: air,
                });
            }
        }
        if y == surf {
            return (Some([x, y, z]), ops);
        }
    }
    (None, ops)
}
