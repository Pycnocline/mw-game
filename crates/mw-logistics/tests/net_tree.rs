//! Scanning branching runs (design: networks-from-blocks, step 6).

mod fixtures;

use mw_coord::coord;
use mw_logistics::conduit::ConduitBlocks;
use mw_logistics::net::BlockKinds;
use mw_logistics::net_tree::{scan_tree, End, Start, Tree, TreeError};
use mw_logistics::tag::TagMap;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, Registry};
use std::collections::HashMap;

struct Grid(HashMap<BlockPos, BlockId>);
impl BlockAccess for Grid {
    fn block(&self, p: BlockPos) -> Option<BlockId> {
        self.0.get(&p).copied()
    }
}

struct Fx {
    reg: Registry,
    blocks: ConduitBlocks,
}

fn at(x: i32, z: i32) -> BlockPos {
    BlockPos::new(coord(x), 0, coord(z))
}

impl Fx {
    fn new() -> Self {
        let reg = fixtures::registry();
        let blocks = ConduitBlocks::from_registry(&reg);
        Self { reg, blocks }
    }

    fn grid(&self, cells: &[(BlockPos, &str)]) -> Grid {
        Grid(
            cells
                .iter()
                .map(|(p, n)| (*p, self.reg.lookup(&format!("base:{n}")).unwrap()))
                .collect(),
        )
    }

    fn scan(&self, g: &Grid, tags: &TagMap, seed: BlockPos) -> Result<Tree, TreeError> {
        let id = |n: &str| self.reg.lookup(&format!("base:{n}")).unwrap();
        let endpoints = [id("chest"), id("press"), id("tank")];
        let containers = [id("chest"), id("tank")];
        let ends = BlockKinds {
            world: g,
            endpoints: &endpoints,
            containers: &containers,
        };
        scan_tree(g, &self.blocks, tags, &ends, seed)
    }
}

/// 箱子在 (0,0)，主干沿 x 到岔口 (3,0)，一路向 +z 通到机器 (3,2)，另一路沿 x 通到机器 (5,0)。
fn tee(f: &Fx) -> Grid {
    f.grid(&[
        (at(0, 0), "chest"),
        (at(1, 0), "pipe_t0"),
        (at(2, 0), "pipe_t3"),
        (at(3, 0), "pipe_t1"),
        (at(3, 1), "pipe_t0"),
        (at(3, 2), "press"),
        (at(4, 0), "pipe_t0"),
        (at(5, 0), "press"),
    ])
}

#[test]
fn a_tee_splits_into_a_trunk_and_two_branches_whichever_cell_is_the_seed() {
    let f = Fx::new();
    let g = tee(&f);
    let first = f.scan(&g, &TagMap::default(), at(1, 0)).unwrap();
    for seed in [at(2, 0), at(3, 0), at(3, 1), at(4, 0)] {
        assert_eq!(f.scan(&g, &TagMap::default(), seed).unwrap(), first);
    }
    assert_eq!(first.source, at(0, 0));
    assert_eq!(first.forks, vec![(at(3, 0), 1, false)]);
    assert_eq!(first.cells.len(), 5);
    let trunk = &first.segments[0];
    assert_eq!((trunk.from, trunk.to), (Start::Root, End::Fork(at(3, 0))));
    assert_eq!(trunk.cells, vec![at(1, 0), at(2, 0)]);
    assert_eq!(trunk.tiers, vec![0, 3]);
    // 出口按坐标排序：先 (3,1)（x 相同，z 更小的在前），再 (4,0)。
    let exits: Vec<_> = first.segments[1..]
        .iter()
        .map(|s| (s.cells[0], s.to))
        .collect();
    assert_eq!(
        exits,
        vec![
            (at(3, 1), End::Target(at(3, 2))),
            (at(4, 0), End::Target(at(5, 0)))
        ]
    );
}

#[test]
fn a_run_without_forks_is_left_to_the_plain_chain_scan() {
    let f = Fx::new();
    let g = f.grid(&[
        (at(0, 0), "chest"),
        (at(1, 0), "pipe_t0"),
        (at(2, 0), "press"),
    ]);
    assert_eq!(
        f.scan(&g, &TagMap::default(), at(1, 0)),
        Err(TreeError::NoForks)
    );
}

#[test]
fn a_leaf_without_an_endpoint_refuses_the_whole_run() {
    let f = Fx::new();
    let mut cells = vec![
        (at(0, 0), "chest"),
        (at(1, 0), "pipe_t0"),
        (at(2, 0), "pipe_t0"),
        (at(2, 1), "pipe_t0"),
        (at(3, 0), "pipe_t0"),
        (at(4, 0), "press"),
    ];
    let g = f.grid(&cells);
    assert_eq!(
        f.scan(&g, &TagMap::default(), at(1, 0)),
        Err(TreeError::NoEndpoint(at(2, 1)))
    );
    cells.push((at(2, 2), "press"));
    let g = f.grid(&cells);
    assert!(f.scan(&g, &TagMap::default(), at(1, 0)).is_ok());
}

#[test]
fn a_loop_is_refused() {
    let f = Fx::new();
    let g = f.grid(&[
        (at(0, 0), "pipe_t0"),
        (at(1, 0), "pipe_t0"),
        (at(0, 1), "pipe_t0"),
        (at(1, 1), "pipe_t0"),
    ]);
    assert_eq!(
        f.scan(&g, &TagMap::default(), at(0, 0)),
        Err(TreeError::Loop)
    );
}

#[test]
fn two_forks_side_by_side_make_an_empty_segment() {
    let f = Fx::new();
    // 岔口 (2,0) 与 (3,0) 相邻，各自带两路出口。
    let g = f.grid(&[
        (at(0, 0), "chest"),
        (at(1, 0), "pipe_t0"),
        (at(2, 0), "pipe_t0"),
        (at(2, 1), "pipe_t0"),
        (at(2, 2), "press"),
        (at(3, 0), "pipe_t0"),
        (at(3, -1), "pipe_t0"),
        (at(3, -2), "press"),
        (at(4, 0), "pipe_t0"),
        (at(5, 0), "press"),
    ]);
    let t = f.scan(&g, &TagMap::default(), at(1, 0)).unwrap();
    assert_eq!(t.forks.len(), 2);
    assert!(t.segments.iter().any(|s| s.cells.is_empty()
        && s.from == Start::Fork(at(2, 0))
        && s.to == End::Fork(at(3, 0))));
    let targets: Vec<_> = t
        .segments
        .iter()
        .filter_map(|s| match s.to {
            End::Target(e) => Some(e),
            End::Fork(_) => None,
        })
        .collect();
    assert_eq!(targets, vec![at(2, 2), at(3, -2), at(5, 0)]);
}
