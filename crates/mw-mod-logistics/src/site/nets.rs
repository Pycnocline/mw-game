//! 管格的连通分组，和一次重建要重扫的范围。
//!
//! 事件只记下受影响的格子（[`Scope`]）。重建时，这些格子和它们邻格所在的组重新扫描，
//! 其余组的结果、线和货物原样留着。组的身份是组里坐标最小的格，处理次序也按它，
//! 与从头逐格扫描的次序一致。

use mw_logistics::conduit::Family;
use mw_world::{BlockAccess, BlockId, BlockPos, ChunkPos, Coord, World, CHUNK_SIZE};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ops::RangeInclusive;

use super::conduits::Conduits;

/// 从上次重建起受影响的格子。
#[derive(Clone, Debug, Default)]
pub struct Scope {
    all: bool,
    cells: BTreeSet<BlockPos>,
}

impl Scope {
    /// 全部管网。
    pub fn everything() -> Self {
        Self {
            all: true,
            cells: BTreeSet::new(),
        }
    }

    /// 加进一格。它自己和六个邻格所在的管网都会重扫。
    pub fn add(&mut self, cell: BlockPos) {
        if !self.all {
            self.cells.insert(cell);
        }
    }

    /// 并入另一个范围。
    pub fn merge(&mut self, other: &Self) {
        if other.all {
            *self = Self::everything();
        } else if !self.all {
            self.cells.extend(&other.cells);
        }
    }

    /// 加进一个区块里和贴着它的已知格子。区块载入、卸载时，两边的端点和连通都会变。
    /// `known` 只需给出 [`slab`] 范围内的格子。
    pub(super) fn add_chunk(&mut self, chunk: ChunkPos, known: impl Iterator<Item = BlockPos>) {
        if self.all {
            return;
        }
        let (low, high) = around_chunk(chunk);
        self.cells.extend(
            known.filter(|p| (low.y..=high.y).contains(&p.y) && (low.z..=high.z).contains(&p.z)),
        );
    }
}

fn around_chunk(chunk: ChunkPos) -> (BlockPos, BlockPos) {
    let low = chunk.origin().offset([-1; 3]);
    (low, low.offset([CHUNK_SIZE + 1; 3]))
}

/// 与一个区块同一 x 段（两边各多一格）的坐标范围，用来从有序表里取候选格子。
pub(super) fn slab(chunk: ChunkPos) -> RangeInclusive<BlockPos> {
    let (low, high) = around_chunk(chunk);
    BlockPos::new(low.x, Coord::MIN, Coord::MIN)..=BlockPos::new(high.x, Coord::MAX, Coord::MAX)
}

/// 一类管子的全部分组，只存格子归属。
#[derive(Default)]
pub(super) struct Nets {
    nets: BTreeMap<BlockPos, Vec<BlockPos>>,
    head_of: HashMap<BlockPos, BlockPos>,
    /// 路径完整但端点打不开的组，每次重建都要再试。
    retry: BTreeSet<BlockPos>,
    /// 还没载入的区块和挨着它的组。宿主可以不通知没有设备的区块载入，
    /// 所以每次重建都看一眼这些区块来了没有。
    waiting: BTreeMap<ChunkPos, BTreeSet<BlockPos>>,
}

/// 一次重扫的结果。组的身份见模块说明，同一个身份可以既在旧组里也在新组里。
#[derive(Default)]
pub(super) struct Rescan {
    /// 作废的旧组。
    pub gone: BTreeSet<BlockPos>,
    /// 重新分出来的组，按身份升序。
    pub fresh: Vec<BlockPos>,
}

impl Nets {
    /// 按范围重新分组。`pipes` 是这一类管子的全部已知格子。
    pub fn rescan(
        &mut self,
        scope: Scope,
        pipes: &BTreeSet<BlockPos>,
        world: &World,
        conduits: &Conduits,
    ) -> Rescan {
        let mut out = Rescan::default();
        if scope.all {
            out.gone = std::mem::take(self).nets.into_keys().collect();
            self.group(pipes.iter().copied(), world, conduits, &mut out.fresh);
            return out;
        }
        let mut seeds = BTreeSet::new();
        for cell in scope.cells {
            seeds.extend(around(cell).chain([cell]).filter(|c| pipes.contains(c)));
            out.gone.extend(self.head_of.get(&cell));
        }
        out.gone
            .extend(seeds.iter().filter_map(|c| self.head_of.get(c)));
        out.gone.extend(&self.retry);
        self.waiting.retain(|&chunk, heads| {
            let missing = world.chunk(chunk).is_none();
            if !missing {
                out.gone.extend(heads.iter());
            }
            missing
        });
        for head in &out.gone {
            self.retry.remove(head);
            for cell in self.nets.remove(head).into_iter().flatten() {
                self.head_of.remove(&cell);
                if pipes.contains(&cell) {
                    seeds.insert(cell);
                }
            }
        }
        self.group(seeds.into_iter(), world, conduits, &mut out.fresh);
        out
    }

    /// 记下这一组下次重建时还要再试。
    pub fn retry(&mut self, head: BlockPos) {
        self.retry.insert(head);
    }

    /// 已在运行的管线因部分区块卸载未被重扫出来时，保留它对格子的归属，
    /// 以便后续改动已载入的格子能找到它，缺少的区块载入时也会重新扫描。
    pub fn keep(&mut self, head: BlockPos, cells: Vec<BlockPos>, missing: BTreeSet<ChunkPos>) {
        let mut stale = BTreeSet::new();
        for &c in &cells {
            if let Some(&old) = self.head_of.get(&c) {
                if old != head {
                    stale.insert(old);
                }
            }
        }
        stale.insert(head);
        for old in stale {
            self.retry.remove(&old);
            if let Some(old_cells) = self.nets.remove(&old) {
                for c in old_cells {
                    self.head_of.remove(&c);
                }
            }
            for heads in self.waiting.values_mut() {
                heads.remove(&old);
            }
        }
        for &c in &cells {
            self.head_of.insert(c, head);
        }
        self.nets.insert(head, cells);
        for chunk in missing {
            self.waiting.entry(chunk).or_default().insert(head);
        }
        self.waiting.retain(|_, heads| !heads.is_empty());
    }

    fn group(
        &mut self,
        seeds: impl Iterator<Item = BlockPos>,
        world: &World,
        conduits: &Conduits,
        fresh: &mut Vec<BlockPos>,
    ) {
        for seed in seeds {
            if self.head_of.contains_key(&seed) {
                continue;
            }
            let (cells, missing) = flood(world, conduits, seed);
            let Some(&head) = cells.iter().min() else {
                continue;
            };
            self.head_of.extend(cells.iter().map(|&c| (c, head)));
            self.nets.insert(head, cells);
            for chunk in missing {
                self.waiting.entry(chunk).or_default().insert(head);
            }
            fresh.push(head);
        }
        fresh.sort_unstable();
    }
}

pub(super) fn around(p: BlockPos) -> impl Iterator<Item = BlockPos> {
    [
        [1, 0, 0],
        [-1, 0, 0],
        [0, 1, 0],
        [0, -1, 0],
        [0, 0, 1],
        [0, 0, -1],
    ]
    .into_iter()
    .map(move |s| p.offset(s))
}

// 与 `seed` 同族同标签的整片连通格子，和它们挨着的未载入区块。
// `seed` 所在区块没载入时没有格子。
fn flood(
    world: &World,
    conduits: &Conduits,
    seed: BlockPos,
) -> (Vec<BlockPos>, BTreeSet<ChunkPos>) {
    let family = |block: BlockId| conduits.blocks().get(block).map(|(f, _)| f);
    let kind: Option<Family> = world.block(seed).and_then(family);
    if kind.is_none() {
        return Default::default();
    }
    let mut missing = BTreeSet::new();
    let tag = conduits.tags().tag_at(seed);
    let mut seen = BTreeSet::from([seed]);
    let mut cells = vec![seed];
    let mut next = 0;
    while let Some(&cell) = cells.get(next) {
        next += 1;
        for n in around(cell) {
            let Some(block) = world.block(n) else {
                missing.insert(n.chunk());
                continue;
            };
            if family(block) == kind && conduits.tags().tag_at(n) == tag && seen.insert(n) {
                cells.push(n);
            }
        }
    }
    (cells, missing)
}
