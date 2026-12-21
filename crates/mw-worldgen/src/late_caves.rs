//! 溶洞石柱与洞内光源（[`crate::late_terrain`] 的姊妹阶段）。
//!
//! 洞穴空气格由纯函数判定：2 ≤ y ≤ 地表−4 且 [`CaveStage::is_cave`]（与洞穴阶段一致），
//! 所以石柱对跨区块也一致。石笋长在一段竖向空洞的最低格，钟乳石挂在最高格，成对出现。

use crate::access::{ChunkAccess, SIZE};
use crate::caves::CaveStage;
use crate::generator::{GenCtx, Stage};
use crate::hash::{below, hash2, hash3};
use crate::late_terrain::LateBlocks;
use crate::lava::LAKE_TOP;
use crate::world_terrain_generation_later::{cave_column, column_pairs};

/// 光源与石笋只在这个高度以下（与洞穴植物一致）；钟乳石可挂得更高，所以石柱列一直扫到 `TOP + MAX_RUN`。
const TOP: i64 = 48;
/// 暂定（待平衡）：每 24 列中有 1 列可能立石柱；其中 60% 的空洞真的立一对。
const COLUMN_GATE: u64 = 24;
const PAIR_PERMILLE: u64 = 600;
/// 空洞至少 3 格高、至多 40 格才立柱；更高的裂谷两端都跳过，保持成对。
const MIN_RUN: i64 = 3;
const MAX_RUN: i64 = 40;
/// 暂定（千分点）：洞苔换掉地面，洞晶与发光菇长在地面空气格。
const MOSS: u64 = 60;
const MUSHROOM: u64 = 14;
const CRYSTAL: u64 = 6;

/// 洞穴之后、洞穴植物之前运行：石柱与光源先占格，植物自然绕开。
pub struct LateCaveStage {
    pub blocks: LateBlocks,
    pub cave: CaveStage,
}

impl LateCaveStage {
    pub fn new(blocks: LateBlocks) -> Self {
        LateCaveStage {
            blocks,
            cave: CaveStage::default(),
        }
    }

    /// 洞穴空气格：与洞穴阶段一致的纯函数判定（熔岩湖以下另算）。
    fn cave_air(&self, seed: i64, (x, y, z): (i64, i64, i64), h: i64) -> bool {
        (2..=h - 4).contains(&y) && self.cave.is_cave(seed, x, y, z)
    }

    /// 熔岩湖之上的洞穴空气：石柱与光源只在这里。
    fn dry_air(&self, seed: i64, at: (i64, i64, i64), h: i64) -> bool {
        at.1 > LAKE_TOP && self.cave_air(seed, at, h)
    }

    /// 洞内光源：洞苔换掉洞穴地面，洞晶与发光菇长在地面空气格。
    fn glow(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess, (x, z): (i64, i64), h: i64) {
        let (_, oy, _) = chunk.origin();
        let (b, seed) = (&self.blocks, ctx.seed);
        for y in oy.max(LAKE_TOP + 2)..(oy + SIZE).min(TOP + 1) {
            let here = (x, y, z);
            let is_air = chunk.get(x, y, z) == Some(ctx.palette.air);
            let roll = below(hash3(seed, 0xC40, x, y, z), 1000);
            if is_air && roll < CRYSTAL + MUSHROOM {
                if self.dry_air(seed, here, h) && !self.cave_air(seed, (x, y - 1, z), h) {
                    let id = if roll < CRYSTAL {
                        b.cave_crystal
                    } else {
                        b.glow_mushroom
                    };
                    chunk.set(x, y, z, id);
                }
            } else if chunk.get(x, y, z).is_some_and(|c| ctx.palette.is_rock(c))
                && below(hash3(seed, 0xC41, x, y, z), 1000) < MOSS
                && self.dry_air(seed, (x, y + 1, z), h)
                && !self.cave_air(seed, here, h)
            {
                chunk.set(x, y, z, b.cave_moss);
            }
        }
    }

    /// 一列里的石笋与钟乳石：找出每段空洞的最低与最高格，成对立柱。
    fn pillars(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess, (x, z): (i64, i64), h: i64) {
        if below(hash2(ctx.seed, 0xC42, x, z), COLUMN_GATE) != 0 {
            return;
        }
        let (_, oy, _) = chunk.origin();
        let seed = ctx.seed;
        let to = (oy + SIZE + MAX_RUN).min(h - 4);
        let mut y = (oy - MAX_RUN).max(LAKE_TOP + 1);
        while y <= to {
            // 一段空洞从“脚下是实心”的空气格开始。
            if !self.dry_air(seed, (x, y, z), h) || self.cave_air(seed, (x, y - 1, z), h) {
                y += 1;
                continue;
            }
            let (low, mut high) = (y, y);
            while high <= to && self.dry_air(seed, (x, high + 1, z), h) {
                high += 1;
            }
            let len = high - low + 1;
            if (MIN_RUN..=MAX_RUN).contains(&len)
                && low <= TOP
                && below(hash3(seed, 0xC43, x, low, z), 1000) < PAIR_PERMILLE
            {
                for (at, floor) in [(low, true), (high, false)] {
                    let id = if cave_column(floor) == "base:stalagmite" {
                        self.blocks.stalagmite
                    } else {
                        self.blocks.stalactite
                    };
                    if chunk.get(x, at, z) == Some(ctx.palette.air) {
                        chunk.set(x, at, z, id);
                    }
                }
            }
            y = high + 1;
        }
    }
}

impl Stage for LateCaveStage {
    fn name(&self) -> &'static str {
        "late-caves"
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        if oy >= TOP + MAX_RUN {
            return;
        }
        for z in oz..oz + SIZE {
            for x in ox..ox + SIZE {
                let h = ctx.height.surface(ctx.seed, x, z);
                self.pillars(ctx, chunk, (x, z), h);
                if oy < TOP {
                    self.glow(ctx, chunk, (x, z), h);
                }
            }
        }
    }
}

/// 一组统计出的石笋与钟乳石数量是否成对（规则里的 [`column_pairs`]）。
pub fn paired(stalagmites: u32, stalactites: u32) -> bool {
    column_pairs(stalagmites, stalactites)
}
