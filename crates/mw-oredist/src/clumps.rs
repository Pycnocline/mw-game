use crate::{parse_table, table::BELT, RegionTable, TableError};
use mw_worldgen::{
    access::SIZE,
    hash::{below, hash3},
    palette::BlockId,
    ChunkAccess, GenCtx, Stage,
};
use std::{
    cmp::Reverse,
    collections::{BTreeSet, BinaryHeap},
    sync::OnceLock,
};

const CELL: i64 = 32;
const REACH: i64 = 5;
const SALT: u32 = 0x434c_0000;
type Pos = [i64; 3];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clump {
    pub anchor: Pos,
    pub kind: u8,
    pub cells: Vec<Pos>,
}

fn neighbors(p: Pos) -> impl Iterator<Item = Pos> {
    (0..6).map(move |i| {
        let mut next = p;
        next[i / 2] += if i % 2 == 0 { 1 } else { -1 };
        next
    })
}

impl Clump {
    pub fn is_crust(&self, p: Pos) -> bool {
        neighbors(p).any(|q| self.cells.binary_search(&q).is_err())
    }
}

fn builtin_weights() -> [u32; 4] {
    static WEIGHTS: OnceLock<[u32; 4]> = OnceLock::new();
    *WEIGHTS.get_or_init(|| {
        let t = parse_table(BELT).expect("内置碎石带表应通过校验");
        std::array::from_fn(|i| t.clumps[i].weight)
    })
}

pub fn clump_cells(seed: i64, cell: Pos) -> Option<Clump> {
    weighted_clump(seed, cell, builtin_weights())
}

/// 从整个边界选择哈希最小的面邻格。坐标是哈希相同时的稳定次序。
pub fn weighted_clump(seed: i64, cell: Pos, weights: [u32; 4]) -> Option<Clump> {
    let [cx, cy, cz] = cell;
    let hash = |slot| hash3(seed, SALT + slot, cx, cy, cz);
    if below(hash(0), 10000) >= 2500 {
        return None;
    }
    let total = weights.iter().map(|&w| u64::from(w)).sum();
    if total == 0 {
        return None;
    }
    let roll = below(hash(1), total);
    let mut end = 0;
    let kind = weights.iter().position(|w| {
        end += u64::from(*w);
        roll < end
    })? as u8;
    let count = 20 + below(hash(2), 10000) as usize % 61;
    let mut anchor = [0; 3];
    for i in 0..3 {
        let offset = REACH + below(hash(3 + i as u32), (CELL - 2 * REACH) as u64) as i64;
        anchor[i] = cell[i].checked_mul(CELL)?.checked_add(offset)?;
        anchor[i].checked_sub(REACH + 1)?;
        anchor[i].checked_add(REACH + 1)?;
    }
    let mut frontier = BinaryHeap::from([Reverse((0u64, anchor))]);
    let mut seen = BTreeSet::from([anchor]);
    let mut cells = Vec::with_capacity(count);
    while cells.len() < count {
        let Reverse((_, p)) = frontier.pop()?;
        cells.push(p);
        for q in neighbors(p) {
            if (0..3).all(|i| q[i].abs_diff(anchor[i]) <= REACH as u64) && seen.insert(q) {
                frontier.push(Reverse((hash3(seed, SALT + 6, q[0], q[1], q[2]), q)));
            }
        }
    }
    cells.sort_unstable();
    Some(Clump {
        anchor,
        kind,
        cells,
    })
}

#[derive(Clone, Copy, Debug)]
pub struct ClumpStage {
    pub crust: BlockId,
    pub rock: BlockId,
    pub ore: [BlockId; 4],
    pub weights: [u32; 4],
}

impl ClumpStage {
    pub fn from_table(
        t: &RegionTable,
        crust: BlockId,
        rock: BlockId,
        ore: [BlockId; 4],
    ) -> Result<Self, TableError> {
        t.check()?;
        if t.region != "belt" {
            return Err(TableError(format!("{}没有矿团表", t.name())));
        }
        Ok(Self {
            crust,
            rock,
            ore,
            weights: std::array::from_fn(|i| t.clumps[i].weight),
        })
    }

    pub fn block_at(&self, seed: i64, c: &Clump, p: Pos) -> Option<BlockId> {
        c.cells.binary_search(&p).ok()?;
        Some(if c.is_crust(p) {
            self.crust
        } else if below(hash3(seed, SALT + 7, p[0], p[1], p[2]), 10000) < 6000 {
            *self.ore.get(usize::from(c.kind))?
        } else {
            self.rock
        })
    }
}

impl Stage for ClumpStage {
    fn name(&self) -> &'static str {
        "clumps"
    }
    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        // 锚点距单元边缘至少五格，整团一定在单元内，枚举与区块相交的单元即可。
        let cells = |o: i64| o.div_euclid(CELL)..=(o + SIZE - 1).div_euclid(CELL);
        for i in cells(ox) {
            for j in cells(oy) {
                for k in cells(oz) {
                    let Some(c) = weighted_clump(ctx.seed, [i, j, k], self.weights) else {
                        continue;
                    };
                    for &p @ [x, y, z] in &c.cells {
                        if (ox..ox + SIZE).contains(&x)
                            && (oy..oy + SIZE).contains(&y)
                            && (oz..oz + SIZE).contains(&z)
                        {
                            if let Some(id) = self.block_at(ctx.seed, &c, p) {
                                chunk.set(x, y, z, id);
                            }
                        }
                    }
                }
            }
        }
    }
}
