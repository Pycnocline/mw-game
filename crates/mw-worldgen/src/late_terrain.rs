//! 后期地形阶段：把 [`crate::world_terrain_generation_later`] 与 [`crate::world_biome_catalog_later`]
//! 的规则接进生成流程——泥浆、硬土层、峭岩、条带岩、水生与林地植被、地标岩（[`crate::late_landmarks`]）；
//! 溶洞石柱与洞内光源在姊妹阶段 [`crate::late_caves`]（洞穴之后、洞穴植物之前）。
//!
//! 全程整数，每一格只由种子和坐标决定，跨区块的结构（石柱对、地标岩）由纯函数在各区块里各自算出，
//! 与加载顺序无关。方块编号由宿主在登记表里查出后交给 [`LateBlocks`]，本阶段不登记方块。
//! 所有密度与分界都是“待平衡”的暂定值，集中在各文件顶部的常量里。

use crate::access::{ChunkAccess, SIZE};
use crate::climate::Biome;
use crate::generator::{GenCtx, Stage};
use crate::hash::{below, hash2, hash3};
use crate::lattice::Layer;
use crate::palette::BlockId;
use crate::terrain::SEA_LEVEL;
use crate::world_biome_catalog_later::has_hardpan;
use crate::world_terrain_generation_later::{
    banded_ok, cattail_ok, crag_allowed, kelp_ok, leaf_pile_ok, mud_allowed, water_lily_ok,
    water_weed_ok, DepthBand, Site,
};

/// 本阶段用到的方块编号，由宿主按名称查出。
#[derive(Clone, Copy, Debug)]
pub struct LateBlocks {
    pub mud: BlockId,
    pub hardpan: BlockId,
    pub crag: BlockId,
    pub banded: BlockId,
    pub cattail: BlockId,
    pub kelp: BlockId,
    pub leaf_pile: BlockId,
    pub water_lily: BlockId,
    pub water_weed: BlockId,
    pub stalagmite: BlockId,
    pub stalactite: BlockId,
    pub cave_moss: BlockId,
    pub glow_mushroom: BlockId,
    pub cave_crystal: BlockId,
    pub boulder: BlockId,
    pub spire: BlockId,
    pub arch: BlockId,
}

/// 暂定（待平衡）：泥浆“低洼”指地表在海平面下 1 格到上 3 格之间。
const MUD_LOW: i64 = SEA_LEVEL - 1;
const MUD_HIGH: i64 = SEA_LEVEL + 3;
/// 暂定：与四邻地表高差达到此值的列算崖壁，赤砂带（峡谷）降一格。
const CLIFF_STEP: i64 = 3;
/// 暂定：中层岩从地表下 16 格起，到 40 格止；更深为深层岩。
const MID_FROM: i64 = 16;
const DEEP_FROM: i64 = 40;
/// 暂定（千分点）：各植被每个合格列的出现率。
const LILY: u64 = 90;
const WEED: u64 = 120;
const KELP: u64 = 100;
const CATTAIL: u64 = 120;
const LEAF_PILE: u64 = 80;

/// 后期地形阶段，在洞穴植物之后运行，只填空气、水和可替换的地表层。
pub struct LateTerrainStage {
    pub blocks: LateBlocks,
}

impl LateTerrainStage {
    pub fn new(blocks: LateBlocks) -> Self {
        LateTerrainStage { blocks }
    }
}

/// 深度带：按“地表下多少格”判定，分界见 [`MID_FROM`]、[`DEEP_FROM`]。
pub fn depth_band(depth: i64) -> DepthBand {
    if depth < MID_FROM {
        DepthBand::Shallow
    } else if depth < DEEP_FROM {
        DepthBand::Mid
    } else {
        DepthBand::Deep
    }
}

fn is_forest(b: Biome) -> bool {
    use Biome::*;
    matches!(
        b,
        Highland | SteamForest | Taiga | Redwood | Rainforest | BirchForest | GoldenWood
    )
}

impl Stage for LateTerrainStage {
    fn name(&self) -> &'static str {
        "late-terrain"
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        for z in oz..oz + SIZE {
            for x in ox..ox + SIZE {
                let h = ctx.height.surface(ctx.seed, x, z);
                let biome = ctx.climate.biome(ctx.seed, x, z);
                let lo = h - DEEP_FROM;
                let hi = h.max(SEA_LEVEL) + 3;
                if oy + SIZE > lo && oy <= hi {
                    self.banded(ctx, chunk, (x, z), h);
                }
                if oy + SIZE > h - 3 && oy <= hi {
                    self.surface(ctx, chunk, (x, z), h, biome);
                }
            }
        }
        crate::late_landmarks::apply(&self.blocks, ctx, chunk);
    }
}

impl LateTerrainStage {
    /// 条带岩：只在中层岩，换掉成片的普通岩石里一道道斜带。
    fn banded(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess, (x, z): (i64, i64), h: i64) {
        if ctx.palette.stone == self.blocks.banded {
            return;
        }
        let patch = Layer::new(0xC30, 20, 100).sample(ctx.seed, x, z);
        if patch <= 0 {
            return;
        }
        let (_, oy, _) = chunk.origin();
        for y in oy.max(h - DEEP_FROM + 1)..(oy + SIZE).min(h - MID_FROM + 1) {
            if banded_ok(depth_band(h - y))
                && (y + x / 4 + z / 4).rem_euclid(7) < 2
                && chunk.get(x, y, z) == Some(ctx.palette.stone)
            {
                chunk.set(x, y, z, self.blocks.banded);
            }
        }
    }

    fn surface(
        &self,
        ctx: &GenCtx,
        chunk: &mut dyn ChunkAccess,
        (x, z): (i64, i64),
        h: i64,
        biome: Biome,
    ) {
        let (b, p) = (&self.blocks, ctx.palette);
        let (top, filler) = biome.ground(p);
        let roll = |salt: u32| below(hash2(ctx.seed, salt, x, z), 1000);
        let swap = |chunk: &mut dyn ChunkAccess, y: i64, to: BlockId| {
            let from = chunk.get(x, y, z);
            if from.is_some_and(|c| c == top || c == filler || p.is_rock(c)) {
                chunk.set(x, y, z, to);
            }
        };
        // 崖壁与峡谷壁：地表三层换成峭岩外观层。
        let step = |dx: i64, dz: i64| h - ctx.height.surface(ctx.seed, x + dx, z + dz);
        let drop = [step(1, 0), step(-1, 0), step(0, 1), step(0, -1)]
            .into_iter()
            .max()
            .unwrap_or(0);
        let wall = drop >= CLIFF_STEP - i64::from(biome == Biome::RedSand);
        if crag_allowed(wall && h > SEA_LEVEL) {
            for y in h - 2..=h {
                swap(chunk, y, b.crag);
            }
            return;
        }
        // 泥浆：湿地低洼处成片，斑块由低频噪声圈出。
        let low = (MUD_LOW..=MUD_HIGH).contains(&h);
        if mud_allowed(biome == Biome::Wetland, low)
            && Layer::new(0xC20, 12, 100).sample(ctx.seed, x, z) > 10
        {
            swap(chunk, h, b.mud);
            return;
        }
        // 硬土层：干草原与赤砂带地表下一层。
        if has_hardpan(biome) {
            swap(chunk, h - 1, b.hardpan);
        }
        let depth = (SEA_LEVEL - h).clamp(0, i64::from(u8::MAX)) as u8;
        let near_water = [(1, 0), (-1, 0), (0, 1), (0, -1)]
            .into_iter()
            .any(|(dx, dz)| ctx.height.surface(ctx.seed, x + dx, z + dz) < SEA_LEVEL);
        let site = Site {
            water_depth: depth,
            shore: h >= SEA_LEVEL && near_water,
            mature_forest: is_forest(biome) && h > SEA_LEVEL,
        };
        if water_lily_ok(&site) && roll(0xC21) < LILY {
            // 水面上的睡莲：水面格是 SEA_LEVEL，莲叶坐在它上面一格（冻面不长）。
            if chunk.get(x, SEA_LEVEL, z) == Some(p.water) {
                put(chunk, (x, SEA_LEVEL + 1, z), p.air, b.water_lily);
            }
        } else if water_weed_ok(&site) && roll(0xC22) < WEED {
            put(chunk, (x, h + 1, z), p.water, b.water_weed);
        } else if kelp_ok(&site) && roll(0xC23) < KELP {
            let tall =
                1 + below(hash3(ctx.seed, 0xC24, x, h, z), u64::from(depth - 1).min(3)) as i64;
            for y in h + 1..=h + tall {
                put(chunk, (x, y, z), p.water, b.kelp);
            }
        } else if cattail_ok(&site) && roll(0xC25) < CATTAIL {
            let (y, from) = if site.shore {
                (h + 1, p.air)
            } else {
                (h + 1, p.water)
            };
            put(chunk, (x, y, z), from, b.cattail);
        } else if leaf_pile_ok(&site) && roll(0xC26) < LEAF_PILE {
            put(chunk, (x, h + 1, z), p.air, b.leaf_pile);
        }
    }
}

/// 只在原来是 `from` 的格子放 `to`。
fn put(chunk: &mut dyn ChunkAccess, (x, y, z): (i64, i64, i64), from: BlockId, to: BlockId) {
    if chunk.get(x, y, z) == Some(from) {
        chunk.set(x, y, z, to);
    }
}
