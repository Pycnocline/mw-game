//! 稀有矿团：由别的包登记的矿块（如晶体网络的共振晶矿）按深度和稀有度撒进岩层。
//!
//! 生成器不认识这些方块。调用方登记好方块后，用 [`crate::Palette::with_rare_ores`]
//! 把编号和规格交给调色板；没有登记时本阶段什么也不做。
//!
//! 每个 16×16×16 的单元至多一个矿团，位置和大小只由种子和单元编号决定；一个区块
//! 检查自己和周围一圈单元的矿团，所以跨区块的矿团两边一致，与加载顺序无关。

use crate::access::{ChunkAccess, SIZE};
use crate::caves::CaveStage;
use crate::generator::{GenCtx, Stage};
use crate::hash::{below, hash3};
use crate::palette::BlockId;
use mw_world::BlockRegistry;

/// 矿团半径上限（格）。大于此值的矿团会被相邻区块漏掉。
pub const MAX_RADIUS: i64 = 3;

/// 一种稀有矿的规格。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RareOre {
    pub block: BlockId,
    /// 矿团中心允许的高度范围（含）。
    pub y_min: i64,
    pub y_max: i64,
    /// 每个单元出现矿团的千分点。
    pub permille: u64,
    /// 矿团半径（格），1 到 [`MAX_RADIUS`]。
    pub radius: i64,
}

/// 晶体网络的两种矿：共振晶矿在中深层，充能共振晶矿更深更稀有。
/// 方块由 `register_vault_blocks` 登记，这里按名称查编号。
pub fn vault_ores(registry: &dyn BlockRegistry) -> Result<Vec<RareOre>, String> {
    let find = |name: &str| {
        registry
            .lookup(name)
            .ok_or_else(|| format!("方块表里没有 {name}"))
    };
    Ok(vec![
        RareOre {
            block: find("base:vault_ore_resonite")?,
            y_min: 8,
            y_max: 44,
            permille: 90,
            radius: 2,
        },
        RareOre {
            block: find("base:vault_ore_resonite_charged")?,
            y_min: 4,
            y_max: 22,
            permille: 25,
            radius: 2,
        },
    ])
}

/// 矿团中心。`None` 表示这个单元没有此矿的矿团。
fn anchor(seed: i64, index: usize, ore: &RareOre, cell: [i64; 3]) -> Option<[i64; 3]> {
    let salt = 0xB00 + index as u32;
    let h = hash3(seed, salt, cell[0], cell[1], cell[2]);
    if below(h, 1000) >= ore.permille {
        return None;
    }
    let at = |axis: u32| {
        cell[axis as usize] * SIZE + below(h.rotate_left(16 + axis * 16), SIZE as u64) as i64
    };
    let c = [at(0), at(1), at(2)];
    (ore.y_min..=ore.y_max).contains(&c[1]).then_some(c)
}

#[derive(Default)]
pub struct RareOreStage {
    cave: CaveStage,
}

impl Stage for RareOreStage {
    fn name(&self) -> &'static str {
        "rare-ores"
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let ores = &ctx.palette.rare;
        if ores.is_empty() {
            return;
        }
        let (ox, oy, oz) = chunk.origin();
        let cell = [
            ox.div_euclid(SIZE),
            oy.div_euclid(SIZE),
            oz.div_euclid(SIZE),
        ];
        for (i, ore) in ores.iter().enumerate() {
            let r = ore.radius.clamp(1, MAX_RADIUS);
            for dz in -1..=1 {
                for dy in -1..=1 {
                    for dx in -1..=1 {
                        let c = [cell[0] + dx, cell[1] + dy, cell[2] + dz];
                        let Some(a) = anchor(ctx.seed, i, ore, c) else {
                            continue;
                        };
                        self.fill(ctx, chunk, ore, a, r);
                    }
                }
            }
        }
    }
}

impl RareOreStage {
    /// 球形矿团，边缘按坐标哈希随机缺角；只替换岩石，不进洞穴，离地表至少 6 格。
    fn fill(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess, ore: &RareOre, a: [i64; 3], r: i64) {
        let (ox, oy, oz) = chunk.origin();
        for z in (a[2] - r).max(oz)..=(a[2] + r).min(oz + SIZE - 1) {
            for y in (a[1] - r).max(oy)..=(a[1] + r).min(oy + SIZE - 1) {
                for x in (a[0] - r).max(ox)..=(a[0] + r).min(ox + SIZE - 1) {
                    let d2 = (x - a[0]).pow(2) + (y - a[1]).pow(2) + (z - a[2]).pow(2);
                    let rim = d2 > (r - 1).max(0).pow(2);
                    if d2 > r * r || (rim && below(hash3(ctx.seed, 0xB80, x, y, z), 100) < 40) {
                        continue;
                    }
                    let rock = chunk.get(x, y, z).is_some_and(|b| ctx.palette.is_rock(b));
                    if rock
                        && y < ctx.height.surface(ctx.seed, x, z) - 6
                        && !self.cave.is_cave(ctx.seed, x, y, z)
                    {
                        chunk.set(x, y, z, ore.block);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchors_are_deterministic_and_respect_range_and_rarity() {
        let ore = RareOre {
            block: BlockId(1),
            y_min: 8,
            y_max: 40,
            permille: 100,
            radius: 2,
        };
        let mut found = 0;
        for x in -20..20 {
            for y in -2..6 {
                for z in -20..20 {
                    let a = anchor(7, 0, &ore, [x, y, z]);
                    assert_eq!(a, anchor(7, 0, &ore, [x, y, z]));
                    if let Some(c) = a {
                        found += 1;
                        assert!((8..=40).contains(&c[1]));
                        assert_eq!(c[0].div_euclid(SIZE), x);
                    }
                }
            }
        }
        // 40×8×40 个单元里，高度合格的约占一半，再乘一成。
        assert!((200..900).contains(&found), "found {found}");
    }
}
