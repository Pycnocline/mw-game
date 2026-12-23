//! 五档确定性坐标散列风化管线与 Pass F 安全兜底。
//!
//! 全部判定只依赖世界坐标与纯整数散列，保护 `UNBREAKABLE` 契约块与受保护 `Fixture`。

use crate::compile::ChunkOp;
use crate::foundation::near_fire;
use crate::ir::Pass;
use crate::palette::BlockPalette;
pub use crate::weather_mats::WeatherMats;
use mw_worldgen::biome::Biome;
use mw_worldgen::hash::{below, hash3_versioned};
use mw_worldgen::ChunkAccess;
use std::collections::BTreeSet;

/// 五档结构风化年龄档位。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AgeProfile {
    /// 完好无损。
    Intact,
    /// 有人居住（轻微磨损）。
    LivedIn,
    /// 风化斑驳。
    Weathered,
    /// 半坍塌遗迹。
    Ruined,
    /// 过度生长（根系、藤蔓与苔藓侵蚀）。
    Overgrown,
}

impl AgeProfile {
    /// 依据站点标识符确定性映射年龄档位。
    pub fn from_site_id(id: u64) -> Self {
        match below(id, 5) {
            0 => Self::Intact,
            1 => Self::LivedIn,
            2 => Self::Weathered,
            3 => Self::Ruined,
            _ => Self::Overgrown,
        }
    }

    /// 墙体裂纹替换千分比。
    pub const fn crack_permille(self) -> u64 {
        match self {
            Self::Intact => 0,
            Self::LivedIn => 40,
            Self::Weathered => 180,
            Self::Ruined => 340,
            Self::Overgrown => 260,
        }
    }

    /// 苔藓/潮湿面侵蚀千分比。
    pub const fn moss_permille(self) -> u64 {
        match self {
            Self::Intact => 0,
            Self::LivedIn => 30,
            Self::Weathered => 160,
            Self::Ruined => 280,
            Self::Overgrown => 450,
        }
    }

    /// 屋顶缺口千分比（不切断主路径阶梯）。
    pub const fn collapse_permille(self) -> u64 {
        match self {
            Self::Intact | Self::LivedIn => 0,
            Self::Weathered => 40,
            Self::Ruined => 180,
            Self::Overgrown => 150,
        }
    }
}

/// 风化管线执行上下文。
pub struct WeatherCtx<'a> {
    /// 世界种子。
    pub seed: i64,
    /// 年龄档位。
    pub age: AgeProfile,
    /// 主导生态。
    pub biome: Biome,
    /// 是否处于地下潮湿环境（启用可选 `late_terrain` 洞穴方块优先叠加）。
    pub underground: bool,
    /// 受保护的设施/主路径坐标集合（风化严禁覆盖）。
    pub protected: &'a BTreeSet<[i64; 3]>,
    /// 火源坐标列表（半径 2 格内跳过积雪并可产生烟熏灼痕）。
    pub fire_sources: &'a [[i64; 3]],
}

/// 对一批操作执行纯坐标散列风化，返回 Pass E 覆写/附加操作列表。
pub fn weather_ops(
    ctx: &WeatherCtx<'_>,
    base_ops: &[ChunkOp],
    palette: &BlockPalette,
) -> Vec<ChunkOp> {
    let env = &palette.env;
    let theme = palette.theme(ctx.biome);
    let cold = matches!(ctx.biome, Biome::Tundra | Biome::Taiga | Biome::SnowRidge);
    let damp = matches!(
        ctx.biome,
        Biome::Wetland | Biome::Riverbank | Biome::Rainforest | Biome::SteamForest
    );
    let occupied: BTreeSet<[i64; 3]> = base_ops
        .iter()
        .filter(|o| o.block != palette.air)
        .map(|o| o.world)
        .collect();
    let free = |pos: [i64; 3]| {
        (1..255).contains(&pos[1]) && !ctx.protected.contains(&pos) && !occupied.contains(&pos)
    };
    let mut out = Vec::new();
    for op in base_ops {
        let [x, y, z] = op.world;
        if op.block == palette.air
            || env.is_unbreakable(op.block)
            || ctx.protected.contains(&op.world)
            || op.pass == Pass::Fixtures
        {
            continue;
        }
        let h = hash3_versioned(1, ctx.seed, 0x5754, x, y, z);
        let roll = below(h, 1000);
        let near_f = near_fire(op.world, ctx.fire_sources);
        let above = [x, y + 1, z];
        if cold
            && op.pass == Pass::Shell
            && free(above)
            && !near_fire(above, ctx.fire_sources)
            && roll < 220
        {
            out.push(ChunkOp {
                pass: Pass::Weathering,
                world: above,
                block: palette.snow_layer,
            });
        }
        if ctx.age == AgeProfile::Intact {
            continue;
        }
        if near_f && op.pass == Pass::Shell && below(h, 10) < 3 {
            let scorch = match below(hash3_versioned(1, ctx.seed, 0x5343, x, y, z), 3) {
                0 => env.cooled_basalt,
                1 => env.deep_stone,
                _ => env.coal_block,
            };
            out.push(ChunkOp {
                pass: Pass::Weathering,
                world: op.world,
                block: scorch,
            });
            continue;
        }
        if ctx.underground
            && (op.block == theme.wall_primary || op.block == theme.floor)
            && roll < ctx.age.moss_permille()
        {
            out.push(ChunkOp {
                pass: Pass::Weathering,
                world: op.world,
                block: palette.damp_underground_moss(ctx.biome),
            });
            if free(above) && below(hash3_versioned(1, ctx.seed, 0x464C, x, y, z), 10) == 0 {
                out.push(ChunkOp {
                    pass: Pass::Weathering,
                    world: above,
                    block: palette.underground_flora(h),
                });
            }
            continue;
        }
        let below_pos = [x, y - 1, z];
        if op.block == theme.wall_primary && roll < ctx.age.crack_permille() {
            let blk = if below(h, 3) == 0 {
                env.cobble
            } else {
                env.cracked_brick
            };
            out.push(ChunkOp {
                pass: Pass::Weathering,
                world: op.world,
                block: blk,
            });
            if ctx.age >= AgeProfile::Ruined && free(below_pos) && below(h, 5) == 0 {
                out.push(ChunkOp {
                    pass: Pass::Weathering,
                    world: below_pos,
                    block: env.cobble,
                });
            }
        } else if damp && op.block == theme.wall_accent && roll < ctx.age.moss_permille() {
            out.push(ChunkOp {
                pass: Pass::Weathering,
                world: op.world,
                block: env.moss_stone,
            });
            if free(below_pos) && below(h, 6) == 0 {
                out.push(ChunkOp {
                    pass: Pass::Weathering,
                    world: below_pos,
                    block: env.vine,
                });
            }
        } else if op.block == theme.roof && roll < ctx.age.collapse_permille() {
            out.push(ChunkOp {
                pass: Pass::Weathering,
                world: op.world,
                block: palette.air,
            });
            if ctx.age == AgeProfile::Overgrown && free(below_pos) && below(h, 8) == 0 {
                out.push(ChunkOp {
                    pass: Pass::Weathering,
                    world: below_pos,
                    block: env.log,
                });
            }
        }
    }
    out
}

/// Pass F 安全兜底：非陷阱区悬空重力方块固化，非淹没室内阻断水/熔岩渗入。
pub fn apply_safety_to_chunk(
    chunk: &mut dyn ChunkAccess,
    palette: &BlockPalette,
    bounds: [[i64; 3]; 2],
    trap_gravity: bool,
    flooded: bool,
) {
    let env = &palette.env;
    let (ox, oy, oz) = chunk.origin();
    let (x0, y0, z0) = (
        bounds[0][0].max(ox),
        bounds[0][1].max(oy).max(1),
        bounds[0][2].max(oz),
    );
    let (x1, y1, z1) = (
        bounds[1][0].min(ox + 15),
        bounds[1][1].min(oy + 15).min(254),
        bounds[1][2].min(oz + 15),
    );
    for y in y0..=y1 {
        for z in z0..=z1 {
            for x in x0..=x1 {
                let Some(id) = chunk.get(x, y, z) else {
                    continue;
                };
                if env.is_unbreakable(id) {
                    continue;
                }
                if !flooded && env.is_fluid(id) {
                    chunk.set(x, y, z, env.deep_stone);
                } else if !trap_gravity
                    && env.is_falling(id)
                    && chunk.get(x, y - 1, z).is_some_and(|b| b == palette.air)
                {
                    let solid = if id == env.gravel {
                        env.stone
                    } else {
                        env.sandstone
                    };
                    chunk.set(x, y, z, solid);
                }
            }
        }
    }
}
