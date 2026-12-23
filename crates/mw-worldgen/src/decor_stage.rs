//! 地表装饰阶段：按地貌带在地表放草、花、蘑菇、芦苇、仙人掌等。
//!
//! 每列的结果只由种子和列坐标决定，只写地表上方一格（仙人掌最多三格），
//! 所以各区块独立生成时与加载顺序无关。只放在空气里，不压树干和树叶。

use crate::access::{ChunkAccess, SIZE};
use crate::climate::Biome;
use crate::decor::Flora;
use crate::generator::{GenCtx, Stage};
use crate::hash::{below, hash2};
use crate::lattice::Layer;
use crate::palette::BlockId;
use crate::terrain::SEA_LEVEL;

/// 地貌带的地表装饰表：（植物，千分之几）。按表顺序累计，掷出千分点落在哪一项就用哪一项。
fn table(biome: Biome) -> &'static [(Flora, u64)] {
    use Flora::*;
    match biome {
        Biome::Meadow => &[
            (GrassTuft, 150),
            (TallGrass, 110),
            (BloomGold, 14),
            (BloomBlue, 12),
            (BloomWhite, 12),
            (BerryBush, 5),
        ],
        Biome::Highland => &[
            (Fern, 60),
            (GrassTuft, 40),
            (TallGrass, 50),
            (ShroomBrown, 10),
            (ShroomRed, 6),
            (BloomViolet, 8),
            (BerryBush, 4),
        ],
        Biome::Taiga => &[
            (NeedleShrub, 35),
            (PineSprout, 18),
            (ShroomPale, 8),
            (Fern, 12),
            (BerryBush, 4),
        ],
        Biome::Tundra => &[(SnowTuft, 30), (IceBloom, 8)],
        Biome::Wetland => &[(GrassTuft, 40), (Cattail, 40), (BogFlower, 16)],
        Biome::SteamForest => &[(Fern, 50), (GlowFern, 40), (SporeBulb, 16)],
        Biome::Scrub => &[(DryTuft, 60), (DryBush, 40), (ThornShrub, 25), (Shrub, 20)],
        Biome::Riverbank => &[
            (GrassTuft, 70),
            (TallGrass, 70),
            (Cattail, 14),
            (BloomBlue, 14),
            (Shrub, 8),
            (BerryBush, 6),
        ],
        Biome::SnowRidge => &[(SnowTuft, 25), (IceBloom, 6)],
        Biome::GravelFlat => &[(DryTuft, 25), (Shrub, 14), (BloomWhite, 4)],
        Biome::RedSand => &[(DryTuft, 14), (DryBush, 10)],
        Biome::LavenderHills => &[(Lavender, 420), (TallGrass, 60), (GrassTuft, 120)],
        Biome::FlowerPlain => &[
            (GrassTuft, 160),
            (TallGrass, 35),
            (BloomRed, 45),
            (BloomPink, 45),
            (BloomGold, 40),
            (BloomBlue, 30),
            (BloomWhite, 40),
        ],
        Biome::Redwood => &[
            (Fern, 160),
            (TallGrass, 140),
            (GrassTuft, 90),
            (ShroomBrown, 8),
            (BerryBush, 5),
        ],
        Biome::Rainforest => &[
            (TallGrass, 180),
            (Fern, 120),
            (GrassTuft, 100),
            (BloomRed, 8),
            (Shrub, 30),
        ],
        Biome::Grove => &[
            (GrassTuft, 110),
            (TallGrass, 50),
            (BloomWhite, 10),
            (Shrub, 6),
            (BerryBush, 10),
        ],
        Biome::BirchForest => &[
            (GrassTuft, 100),
            (TallGrass, 60),
            (BloomWhite, 20),
            (BloomPink, 12),
            (Fern, 20),
            (BerryBush, 8),
        ],
        Biome::GoldenWood => &[
            (GrassTuft, 80),
            (DryTuft, 60),
            (ShroomRed, 12),
            (ShroomBrown, 12),
            (BloomGold, 16),
        ],
    }
}

/// 水边芦苇的百分比。
fn shore_reeds(biome: Biome) -> u64 {
    match biome {
        Biome::Wetland => 22,
        Biome::Rainforest => 16,
        Biome::Riverbank => 7,
        _ => 0,
    }
}

/// 海草只长在这么深以内的水底。
const SEAGRASS_DEPTH: i64 = 9;

/// 浅水底海草的百分比：冷水和赤砂带不长。
fn seagrass(biome: Biome) -> u64 {
    match biome {
        Biome::Tundra | Biome::Taiga | Biome::SnowRidge | Biome::RedSand => 0,
        Biome::Wetland | Biome::Rainforest => 18,
        _ => 10,
    }
}

/// 高草成片：同一片里密到连成一丛，片与片之间几乎没有。
const TALL_PATCH: Layer = Layer::new(0x902, 13, 100);

/// 该列高草权重的百分比，15 到 420，由 [`TALL_PATCH`] 决定。
fn tall_share(seed: i64, x: i64, z: i64) -> u64 {
    (60 + 5 * TALL_PATCH.sample(seed, x, z)).clamp(15, 420) as u64
}

/// 掷到的植物。千分点超出表的总和则不放。`tall` 是高草权重的百分比。
fn pick(table: &[(Flora, u64)], roll: u64, tall: u64) -> Option<Flora> {
    let mut acc = 0;
    for &(f, w) in table {
        acc += if f == Flora::TallGrass {
            w * tall / 100
        } else {
            w
        };
        if roll < acc {
            return Some(f);
        }
    }
    None
}

pub struct DecorStage;

impl Stage for DecorStage {
    fn name(&self) -> &'static str {
        "decor"
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        let (p, d) = (ctx.palette, &ctx.palette.decor);
        for z in oz..oz + SIZE {
            for x in ox..ox + SIZE {
                let h = ctx.height.surface(ctx.seed, x, z);
                if h + 1 < oy || h >= oy + SIZE {
                    continue;
                }
                let biome = ctx.climate.biome(ctx.seed, x, z);
                let hash = hash2(ctx.seed, 0x901, x, z);
                let ground = chunk.get(x, h, z);
                let (top, _) = biome.ground(p);
                // 沙滩、雪线以上和水下不放（芦苇另算）。
                if h > SEA_LEVEL + 1 && ground == Some(top) && h < 118 {
                    if biome == Biome::RedSand {
                        cactus(ctx, chunk, (x, h, z), hash);
                    }
                    let tall = tall_share(ctx.seed, x, z);
                    if let Some(f) = pick(table(biome), below(hash.rotate_left(16), 1000), tall) {
                        place(chunk, (x, h + 1, z), d.flora(f), p.air);
                    }
                } else if (SEA_LEVEL - SEAGRASS_DEPTH..=SEA_LEVEL - 2).contains(&h) {
                    let soft = [p.sand, p.dirt, p.gravel, p.grass, d.clay, d.silt];
                    let roll = below(hash.rotate_left(16), 100);
                    if ground.is_some_and(|g| soft.contains(&g)) && roll < seagrass(biome) {
                        place(chunk, (x, h + 1, z), d.flora(Flora::Seagrass), p.water);
                    }
                } else if (SEA_LEVEL..=SEA_LEVEL + 2).contains(&h)
                    && below(hash.rotate_left(16), 100) < shore_reeds(biome)
                {
                    place(chunk, (x, h + 1, z), d.flora(Flora::Reed), p.air);
                }
            }
        }
    }
}

fn place(chunk: &mut dyn ChunkAccess, at: (i64, i64, i64), id: BlockId, into: BlockId) {
    if chunk.get(at.0, at.1, at.2) == Some(into) {
        chunk.set(at.0, at.1, at.2, id);
    }
}

/// 仙人掌：赤砂带每千列 8 根，高 1 到 3，顶上偶尔开花。
fn cactus(ctx: &GenCtx, chunk: &mut dyn ChunkAccess, at: (i64, i64, i64), hash: u64) {
    if below(hash.rotate_left(40), 1000) >= 8 {
        return;
    }
    let (p, d) = (ctx.palette, &ctx.palette.decor);
    let height = 1 + below(hash.rotate_left(8), 3) as i64;
    for dy in 1..=height {
        place(chunk, (at.0, at.1 + dy, at.2), d.cactus, p.air);
    }
    if below(hash.rotate_left(52), 100) < 40 {
        place(
            chunk,
            (at.0, at.1 + height + 1, at.2),
            d.flora(Flora::CactusFlower),
            p.air,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_fit_within_a_thousand_and_pick_follows_order() {
        for b in Biome::ALL {
            let t = table(b);
            assert!(t.iter().map(|e| e.1).sum::<u64>() <= 1000, "{b:?}");
            assert_eq!(pick(t, 0, 100), Some(t[0].0));
            let sum: u64 = t.iter().map(|e| e.1).sum();
            assert_eq!(pick(t, sum, 100), None, "超出总和不放");
            assert_eq!(pick(t, sum - 1, 100), t.last().map(|e| e.0));
        }
    }

    #[test]
    fn tall_grass_grows_in_patches() {
        // 按 13 格一片看，满片与空档都要常见，总量和表里的权重相差不大。
        let shares: Vec<u64> = (0..90_000)
            .map(|i| tall_share(7, i % 300, i / 300))
            .collect();
        let part =
            |f: fn(&u64) -> bool| shares.iter().filter(|s| f(s)).count() * 100 / shares.len();
        assert!(part(|s| *s >= 200) >= 15, "成片的地方太少");
        assert!(part(|s| *s <= 30) >= 20, "空档太少");
        let mean = shares.iter().sum::<u64>() / shares.len() as u64;
        assert!((80..160).contains(&mean), "平均 {mean}%");
    }
}
