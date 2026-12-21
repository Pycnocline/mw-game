//! 传输节点的管网搜索：从节点出发按管段广度遍历，得到有序的目的地列表。
//!
//! 距离相同按坐标顺序。每个目的地带着一路上的限制：路径上所有有名单的管格各给一份白名单
//! （物品必须同时在所有名单里），限量管给出上限（取最小）。被筛管挡住的目的地对该物品不可达。

use super::*;
use mw_world::BlockAccess;

const STEPS: [[i32; 3]; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];

/// 一个目的地和通往它的路上的限制。
pub(super) struct Reach {
    pub pos: BlockPos,
    /// 路上每份白名单；空表示不过滤。
    pub allow: Vec<Vec<u32>>,
    /// 路上最小的每种物品上限。
    pub cap: Option<u32>,
    /// 货走过的管格，从贴着节点的一格到贴着目的地的一格，带各格的档位。
    pub path: Vec<(BlockPos, u8)>,
}

/// 搜索结果：源容器的位置和有序的目的地。
pub(super) struct Found {
    /// 搜索到的所有管格：这些格子由节点负责，不再当直链扫。
    pub cells: BTreeSet<BlockPos>,
    pub source: BlockPos,
    pub dests: Vec<Reach>,
}

#[derive(Clone)]
struct Trail {
    allow: Vec<Vec<u32>>,
    cap: Option<u32>,
}

impl Pipes {
    /// 从节点 `node` 搜索。节点要贴一个箱子当源，没有就返回 `None`。
    pub(super) fn search<C: ChestAccess>(
        &self,
        world: &World,
        conduits: &Conduits,
        factory: &Factory,
        chests: &C,
        node: BlockPos,
    ) -> Option<Found> {
        let is_end = |p: BlockPos| {
            factory.machines.machine_at(p).is_some() || chests.is_chest_block(world, p)
        };
        let is_source = |p: BlockPos| chests.is_chest_block(world, p);
        self.search_ends(world, conduits, node, &is_source, &is_end)
    }

    /// 同 [`Self::search`]，终点由 `is_end` 决定：调度网把别的调度节点当终点。
    pub(super) fn search_ends(
        &self,
        world: &World,
        conduits: &Conduits,
        node: BlockPos,
        is_source: &dyn Fn(BlockPos) -> bool,
        is_end: &dyn Fn(BlockPos) -> bool,
    ) -> Option<Found> {
        let source = STEPS
            .iter()
            .map(|s| node.offset(*s))
            .find(|&p| is_source(p))?;
        let tags = conduits.tags();
        let is_pipe = |p: BlockPos| {
            world
                .block(p)
                .and_then(|id| conduits.blocks().get(id))
                .is_some_and(|(f, _)| f == Family::ItemPipe)
        };
        let trail_into = |from: Option<&Trail>, cell: BlockPos| {
            let mut t = from.cloned().unwrap_or(Trail {
                allow: Vec::new(),
                cap: None,
            });
            if let Some(list) = self.filters.get(&cell) {
                t.allow.push(list.clone());
            }
            if let Some(&c) = self.limits.get(&cell) {
                t.cap = Some(t.cap.map_or(c, |o| o.min(c)));
            }
            t
        };
        let tier_at = |p: BlockPos| {
            world
                .block(p)
                .and_then(|id| conduits.blocks().get(id))
                .map_or(0, |(_, t)| t)
        };
        let mut seen: BTreeMap<BlockPos, Trail> = BTreeMap::new();
        let mut parent: BTreeMap<BlockPos, Option<BlockPos>> = BTreeMap::new();
        let mut level: Vec<BlockPos> = STEPS
            .iter()
            .map(|s| node.offset(*s))
            .filter(|&p| is_pipe(p))
            .collect();
        level.sort();
        level.dedup();
        for &c in &level {
            seen.insert(c, trail_into(None, c));
            parent.insert(c, None);
        }
        let mut found: BTreeMap<BlockPos, Reach> = BTreeMap::new();
        let mut order: Vec<BlockPos> = Vec::new();
        while !level.is_empty() {
            let mut next: Vec<BlockPos> = Vec::new();
            for &cell in &level {
                let trail = seen[&cell].clone();
                let tag = tags.tag_at(cell);
                let mut ends: Vec<BlockPos> = STEPS
                    .iter()
                    .map(|s| cell.offset(*s))
                    .filter(|&p| p != node && p != source && is_end(p))
                    .collect();
                ends.sort();
                for e in ends {
                    if let std::collections::btree_map::Entry::Vacant(v) = found.entry(e) {
                        let mut path = Vec::new();
                        let mut at = Some(cell);
                        while let Some(c) = at {
                            path.push((c, tier_at(c)));
                            at = parent.get(&c).copied().flatten();
                        }
                        path.reverse();
                        v.insert(Reach {
                            pos: e,
                            allow: trail.allow.clone(),
                            cap: trail.cap,
                            path,
                        });
                        order.push(e);
                    }
                }
                for s in STEPS {
                    let n = cell.offset(s);
                    if is_pipe(n) && tags.tag_at(n) == tag && !seen.contains_key(&n) {
                        seen.insert(n, trail_into(Some(&trail), n));
                        parent.insert(n, Some(cell));
                        next.push(n);
                    }
                }
            }
            next.sort();
            level = next;
        }
        let dests = order.into_iter().filter_map(|p| found.remove(&p)).collect();
        Some(Found {
            cells: seen.into_keys().collect(),
            source,
            dests,
        })
    }
}
