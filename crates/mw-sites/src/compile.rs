//! 站点蓝图编译器：将 [`Piece`] 序列编译为按 `16×16×16` 区块分桶的操作列表。
//!
//! S1 阶段完成 `Cuboid`、`HollowBox`、`Fixture` 的 6 遍栅格化与每层级最小烟测原型；
//! `Arch`、`Ring`、`Stair` 保持无操作预留给 S2。

use crate::ir::{FixtureKind, Pass, Piece};
use crate::palette::{BlockPalette, MatToken};
use crate::plan::Tier;
use crate::sieve::PlannedSite;
pub use crate::smoke::smoke_pieces;
use mw_world::BlockId;
use mw_worldgen::access::SIZE;
use mw_worldgen::biome::Biome;
use std::collections::BTreeMap;

/// 归入单个 `16×16×16` 区块桶的一条写入操作。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChunkOp {
    /// 所属绘制遍次。
    pub pass: Pass,
    /// 世界坐标 `[x, y, z]`。
    pub world: [i64; 3],
    /// 待写入方块编号。
    pub block: BlockId,
}

/// 已编译并按 `16×16×16` 区块分桶索引的站点蓝图。
#[derive(Clone, Debug)]
pub struct CompiledSite {
    /// 站点标识。
    pub id: u64,
    /// 所属层级。
    pub tier: Tier,
    /// 按区块坐标 `(cx, cy, cz)` 索引的操作桶（`BTreeMap` 保证顺序确定）。
    pub buckets: BTreeMap<(i64, i64, i64), Vec<ChunkOp>>,
}

impl CompiledSite {
    /// 取出覆盖指定区块原点 `(ox, oy, oz)` 的操作列表（无命中返回空切片）。
    pub fn bucket(&self, ox: i64, oy: i64, oz: i64) -> &[ChunkOp] {
        let key = (
            ox.div_euclid(SIZE),
            oy.div_euclid(SIZE),
            oz.div_euclid(SIZE),
        );
        self.buckets.get(&key).map(Vec::as_slice).unwrap_or(&[])
    }
}

fn resolve_fixture(palette: &BlockPalette, kind: FixtureKind) -> BlockId {
    match kind {
        FixtureKind::Lantern => palette.lantern,
        FixtureKind::Torch => palette.torch,
        FixtureKind::Campfire => palette.campfire,
        FixtureKind::Bell => palette.bell,
        FixtureKind::Workbench => palette.workbench,
        FixtureKind::Furnace => palette.furnace,
        FixtureKind::Chest => palette.chest,
        FixtureKind::SealedChest => palette.sealed_chest,
        FixtureKind::SealedArchive => palette.sealed_archive,
        FixtureKind::SignalLamp => palette
            .signals
            .and_then(|s| s.signal_lamp)
            .unwrap_or(palette.lantern),
    }
}

/// 将站点及原语序列编译为按 `16×16×16` 区块分桶、按 6 遍顺序排好的 [`CompiledSite`]。
pub fn compile_site_pieces(
    site: &PlannedSite,
    pieces: &[Piece],
    palette: &BlockPalette,
) -> CompiledSite {
    let biome: Biome = site.metrics.dominant_biome;
    let mut buckets: BTreeMap<(i64, i64, i64), Vec<ChunkOp>> = BTreeMap::new();
    let mut push = |pass: Pass, lx: i16, ly: i16, lz: i16, block: BlockId| {
        let wx = site.anchor[0] + i64::from(lx);
        let wy = site.anchor[1] + i64::from(ly);
        let wz = site.anchor[2] + i64::from(lz);
        if !(1..255).contains(&wy) {
            return;
        }
        let key = (
            wx.div_euclid(SIZE),
            wy.div_euclid(SIZE),
            wz.div_euclid(SIZE),
        );
        buckets.entry(key).or_default().push(ChunkOp {
            pass,
            world: [wx, wy, wz],
            block,
        });
    };

    for piece in pieces {
        match *piece {
            Piece::Cuboid {
                min, max, token, ..
            } => {
                let block = palette.resolve(biome, token);
                let pass = match token {
                    MatToken::Air => Pass::Excavate,
                    MatToken::Floor | MatToken::DockPlank => Pass::Foundation,
                    _ => Pass::Shell,
                };
                for y in min[1]..=max[1] {
                    for z in min[2]..=max[2] {
                        for x in min[0]..=max[0] {
                            push(pass, x, y, z, block);
                        }
                    }
                }
            }
            Piece::HollowBox {
                min,
                max,
                wall,
                air,
            } => {
                let block = palette.resolve(biome, wall);
                for y in min[1]..=max[1] {
                    for z in min[2]..=max[2] {
                        for x in min[0]..=max[0] {
                            let edge = x == min[0]
                                || x == max[0]
                                || y == min[1]
                                || y == max[1]
                                || z == min[2]
                                || z == max[2];
                            if edge {
                                push(Pass::Shell, x, y, z, block);
                            } else if air {
                                push(Pass::Excavate, x, y, z, palette.air);
                            }
                        }
                    }
                }
            }
            Piece::Fixture { pos, kind, .. } => {
                push(
                    Pass::Fixtures,
                    pos[0],
                    pos[1],
                    pos[2],
                    resolve_fixture(palette, kind),
                );
            }
            // S2 参数化算子预留：Arch / Ring / Stair 在 S1 不展开几何。
            Piece::Arch { .. } | Piece::Ring { .. } | Piece::Stair { .. } => {}
        }
    }

    for ops in buckets.values_mut() {
        ops.sort_by_key(|op| (op.pass, op.world[1], op.world[2], op.world[0]));
    }
    CompiledSite {
        id: site.id,
        tier: site.tier,
        buckets,
    }
}
