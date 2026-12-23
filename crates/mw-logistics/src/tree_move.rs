//! Moving a branching run to other cells: the same pipes, shifted or turned.
//!
//! [`crate::net_tree::scan_tree`] numbers segments and exits by neighbour order, so turning a run
//! renumbers them. [`Tree::relaid`] predicts the tree a scan at the new place finds, and says
//! where each old segment, fork and exit went, so cargo and exit lists can follow.

use crate::net_tree::{End, Segment, Start, Tree};
use crate::tree_link::{ForkState, TreeState};
use mw_world::BlockPos;

/// A tree at its new place, with the old numbering.
pub struct Relaid {
    /// What a scan at the new place finds, as long as the source stays the source.
    pub tree: Tree,
    /// Old segment index of each new segment.
    segments: Vec<usize>,
    /// Old fork index of each new fork.
    forks: Vec<usize>,
    /// For each new fork, the old exit number of each new exit.
    exits: Vec<Vec<usize>>,
}

fn exits_of(tree: &Tree, fork: BlockPos) -> Vec<usize> {
    let all = tree.segments.iter().enumerate();
    all.filter(|(_, s)| s.from == Start::Fork(fork))
        .map(|(i, _)| i)
        .collect()
}

/// The first cell of a segment, or the fork it runs straight into.
fn first(seg: &Segment) -> Option<BlockPos> {
    let next = match seg.to {
        End::Fork(f) => Some(f),
        End::Target(_) => None,
    };
    seg.cells.first().copied().or(next)
}

impl Tree {
    /// This run after every cell and endpoint moved from `p` to `to(p)`. `None` when some
    /// position has nowhere to go.
    pub fn relaid(&self, to: impl Fn(BlockPos) -> Option<BlockPos>) -> Option<Relaid> {
        let mut cells: Vec<BlockPos> = self.cells.iter().map(|&c| to(c)).collect::<Option<_>>()?;
        cells.sort_unstable();
        let mut forks = Vec::new();
        for (i, &(f, tier, wide)) in self.forks.iter().enumerate() {
            forks.push(((to(f)?, tier, wide), i));
        }
        forks.sort_unstable();
        // Depth first from the root, exits in neighbour order, exactly as a scan walks.
        let root = self.segments.iter().position(|s| s.from == Start::Root)?;
        let (mut order, mut stack) = (Vec::new(), vec![root]);
        while let Some(i) = stack.pop() {
            order.push(i);
            if let End::Fork(f) = self.segments[i].to {
                let mut next = Vec::new();
                for e in exits_of(self, f) {
                    next.push((to(first(&self.segments[e])?)?, e));
                }
                next.sort_unstable();
                stack.extend(next.into_iter().rev().map(|(_, e)| e));
            }
        }
        let mut segments = Vec::new();
        for &i in &order {
            let s = &self.segments[i];
            segments.push(Segment {
                from: match s.from {
                    Start::Root => Start::Root,
                    Start::Fork(f) => Start::Fork(to(f)?),
                },
                to: match s.to {
                    End::Target(t) => End::Target(to(t)?),
                    End::Fork(f) => End::Fork(to(f)?),
                },
                cells: s.cells.iter().map(|&c| to(c)).collect::<Option<_>>()?,
                tiers: s.tiers.clone(),
                wide: s.wide.clone(),
            });
        }
        let old_exit = |fork: usize| {
            let old = exits_of(self, self.forks[fork].0);
            let walked = order.iter();
            walked
                .filter_map(|i| old.iter().position(|e| e == i))
                .collect()
        };
        Some(Relaid {
            exits: forks.iter().map(|&(_, i)| old_exit(i)).collect(),
            tree: Tree {
                family: self.family,
                tag: self.tag,
                source: to(self.source)?,
                cells,
                forks: forks.iter().map(|&(f, _)| f).collect(),
                segments,
            },
            segments: order,
            forks: forks.into_iter().map(|(_, i)| i).collect(),
        })
    }
}

impl Relaid {
    /// The saved state of the old run, renumbered for the new one.
    pub fn state(&self, old: &TreeState) -> TreeState {
        let forks = self.forks.iter().zip(&self.exits).map(|(&i, exits)| {
            let was = old.forks[i];
            let new = |e: usize| exits.iter().position(|&x| x == e);
            ForkState {
                held: was.held,
                choice: was.choice.and_then(new),
                rotation: was.rotation.and_then(|r| new(r as usize)).map(|r| r as u32),
            }
        });
        TreeState {
            lines: self
                .segments
                .iter()
                .map(|&i| old.lines[i].clone())
                .collect(),
            forks: forks.collect(),
        }
    }

    /// The new number of exit `exit` of the fork that now stands at `fork`.
    pub fn exit(&self, fork: BlockPos, exit: u8) -> Option<u8> {
        let at = self.tree.forks.iter().position(|f| f.0 == fork)?;
        let new = self.exits[at].iter().position(|&e| e == exit.into())?;
        u8::try_from(new).ok()
    }
}

#[cfg(test)]
mod tests {
    use crate::belt::LineState;
    use crate::conduit::ConduitBlocks;
    use crate::net::BlockKinds;
    use crate::net_tree::{scan_tree, Tree};
    use crate::tag::TagMap;
    use crate::tree_link::{ForkState, TreeState};
    use mw_coord::coord;
    use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, Registry};
    use std::collections::BTreeMap;

    struct Grid(BTreeMap<BlockPos, BlockId>);
    impl BlockAccess for Grid {
        fn block(&self, p: BlockPos) -> Option<BlockId> {
            Some(self.0.get(&p).copied().unwrap_or(mw_world::AIR))
        }
    }

    fn registry() -> Registry {
        let mut reg = Registry::new();
        for name in ["base:pipe_t0", "base:box", "base:mill"] {
            reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
        }
        reg
    }

    /// One box feeds four mills through two forks, one of them with three exits.
    fn layout() -> Vec<([i32; 3], &'static str)> {
        let pipes = [
            [0, 0, 0],
            [1, 0, 0],
            [2, 0, 0],
            [2, 0, 1],
            [2, 0, 2],
            [1, 0, 2],
            [3, 0, 2],
            [2, 1, 0],
            [3, 0, 0],
        ];
        let mills = [[0, 0, 2], [4, 0, 2], [2, 2, 0], [4, 0, 0]];
        let all = pipes.into_iter().map(|p| (p, "base:pipe_t0"));
        all.chain(mills.map(|p| (p, "base:mill")))
            .chain([([-1, 0, 0], "base:box")])
            .collect()
    }

    fn place(turns: usize, p: BlockPos) -> BlockPos {
        let [x, y, z] = (0..turns).fold([p.x, p.y, p.z], |[x, y, z], _| [z, y, -x]);
        BlockPos::new(x + 100, y + 7, z - 40)
    }

    fn scan(reg: &Registry, turns: Option<usize>) -> Tree {
        let mut grid = Grid(BTreeMap::new());
        let at = |p: [i32; 3]| {
            let p = BlockPos::new(coord(p[0]), coord(p[1]), coord(p[2]));
            turns.map_or(p, |t| place(t, p))
        };
        for (p, name) in layout() {
            grid.0.insert(at(p), reg.lookup(name).unwrap());
        }
        let (bin, mill) = (reg.lookup("base:box"), reg.lookup("base:mill"));
        let ends = BlockKinds {
            world: &grid,
            endpoints: &[mill.unwrap(), bin.unwrap()],
            containers: &[bin.unwrap()],
        };
        let blocks = ConduitBlocks::from_registry(reg);
        scan_tree(&grid, &blocks, &TagMap::default(), &ends, at([0, 0, 0])).unwrap()
    }

    #[test]
    fn a_moved_tree_is_the_tree_a_scan_finds_there() {
        let reg = registry();
        let old = scan(&reg, None);
        for turns in 0..4 {
            let moved = old.relaid(|p| Some(place(turns, p))).unwrap();
            assert_eq!(moved.tree, scan(&reg, Some(turns)), "转 {turns} 次");
        }
        assert!(old.relaid(|p| (p.x < 4).then_some(p)).is_none());
    }

    #[test]
    fn state_and_exits_follow_their_cells() {
        let reg = registry();
        let old = scan(&reg, None);
        let state = TreeState {
            lines: (0..old.segments.len() as u64)
                .map(|n| LineState {
                    slots: Vec::new(),
                    now_ms: n,
                    whitelist: Vec::new(),
                })
                .collect(),
            forks: vec![
                ForkState {
                    held: None,
                    choice: Some(1),
                    rotation: Some(0),
                };
                old.forks.len()
            ],
        };
        // 出口用它的第一格来认。
        let door = |t: &Tree, fork, exit: usize| {
            let e = super::exits_of(t, fork)[exit];
            super::first(&t.segments[e]).unwrap()
        };
        for turns in 0..4 {
            let to = |p| place(turns, p);
            let moved = old.relaid(|p| Some(to(p))).unwrap();
            let new = moved.state(&state);
            for (line, seg) in new.lines.iter().zip(&moved.tree.segments) {
                let was = &old.segments[line.now_ms as usize];
                let cells: Vec<_> = was.cells.iter().map(|&c| to(c)).collect();
                assert_eq!(cells, seg.cells);
            }
            for (f, _, _) in &old.forks {
                let at = moved.tree.forks.iter().position(|x| x.0 == to(*f)).unwrap();
                let choice = new.forks[at].choice.unwrap();
                assert_eq!(door(&moved.tree, to(*f), choice), to(door(&old, *f, 1)));
                let zero = moved.exit(to(*f), 0).unwrap();
                assert_eq!(
                    door(&moved.tree, to(*f), zero.into()),
                    to(door(&old, *f, 0))
                );
            }
        }
    }
}
