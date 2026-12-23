//! Scanning straight runs out of the world (design: networks-from-blocks).

mod fixtures;

use mw_coord::coord;
use mw_logistics::conduit::{ConduitBlocks, Family};
use mw_logistics::net::{scan, BlockKinds, Chain, ContainerFirst, Direction, Skipped};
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

fn fx() -> Fx {
    let reg = fixtures::registry();
    let blocks = ConduitBlocks::from_registry(&reg);
    Fx { reg, blocks }
}

fn p(x: i32) -> BlockPos {
    BlockPos::new(coord(x), 0, 0)
}

impl Fx {
    fn id(&self, n: &str) -> BlockId {
        self.reg.lookup(&format!("base:{n}")).unwrap()
    }

    /// One block per name along the x axis, starting at x = 0.
    fn row(&self, names: &[&str]) -> Grid {
        Grid(
            names
                .iter()
                .enumerate()
                .filter(|(_, n)| **n != "-")
                .map(|(i, n)| (p(i as i32), self.id(n)))
                .collect(),
        )
    }

    fn run(&self, g: &Grid, tags: &TagMap, seed: BlockPos) -> Result<Chain, Skipped> {
        let endpoints = [self.id("chest"), self.id("press"), self.id("tank")];
        let containers = [self.id("chest"), self.id("tank")];
        let ends = BlockKinds {
            world: g,
            endpoints: &endpoints,
            containers: &containers,
        };
        scan(g, &self.blocks, tags, &ends, &ContainerFirst, seed)
    }
}

#[test]
fn chest_to_machine_runs_chest_first_whichever_seed_is_used() {
    let f = fx();
    let g = f.row(&[
        "chest", "pipe_t0", "pipe_t0", "pipe_t0", "pipe_t0", "pipe_t0", "press",
    ]);
    let tags = TagMap::default();
    for seed in [1, 3, 5] {
        let c = f.run(&g, &tags, p(seed)).unwrap();
        assert_eq!((c.source, c.target), (p(0), p(6)));
        assert_eq!(c.cells, (1..=5).map(p).collect::<Vec<_>>());
        assert_eq!(c.family, Family::ItemPipe);
    }
}

#[test]
fn machine_to_chest_flows_to_the_chest_end_reversed() {
    let f = fx();
    let g = f.row(&["press", "pipe_t0", "pipe_t0", "chest"]);
    let c = f.run(&g, &TagMap::default(), p(1)).unwrap();
    // The container end is the source, so the cells are listed from x = 2.
    assert_eq!((c.source, c.target), (p(3), p(0)));
    assert_eq!(c.cells, vec![p(2), p(1)]);
}

#[test]
fn tiers_follow_the_cells() {
    let f = fx();
    let g = f.row(&["chest", "pipe_t0", "pipe_t3", "pipe_t0", "press"]);
    let c = f.run(&g, &TagMap::default(), p(2)).unwrap();
    assert_eq!(c.tiers, vec![0, 3, 0]);
}

#[test]
fn two_containers_or_two_machines_go_from_the_smaller_coordinate() {
    let f = fx();
    let g = f.row(&["chest", "pipe_t0", "tank"]);
    assert_eq!(f.run(&g, &TagMap::default(), p(1)).unwrap().source, p(0));
    let g = f.row(&["press", "pipe_t0", "press"]);
    let c = f.run(&g, &TagMap::default(), p(1)).unwrap();
    assert_eq!((c.source, c.target), (p(0), p(2)));
}

#[test]
fn a_different_tag_cuts_the_run_in_two() {
    let f = fx();
    let g = f.row(&["chest", "pipe_t0", "pipe_t0", "pipe_t0", "press"]);
    let mut tags = TagMap::default();
    tags.set(p(2), 7);
    // The middle cell stands alone with nothing to deliver to.
    assert_eq!(f.run(&g, &tags, p(2)), Err(Skipped::NoEndpoint(p(2))));
    // The outer cells are single cells reaching only one endpoint each.
    assert_eq!(f.run(&g, &tags, p(1)), Err(Skipped::NoEndpoint(p(1))));
}

#[test]
fn a_branch_is_refused_and_named() {
    let f = fx();
    let mut g = f.row(&["chest", "pipe_t0", "pipe_t0", "pipe_t0", "press"]);
    g.0.insert(BlockPos::new(2, 1, 0), f.id("pipe_t0"));
    g.0.insert(BlockPos::new(2, -1, 0), f.id("pipe_t0"));
    assert_eq!(
        f.run(&g, &TagMap::default(), p(1)),
        Err(Skipped::Branch(p(2)))
    );
}

#[test]
fn ends_must_touch_exactly_one_endpoint_and_loops_have_no_ends() {
    let f = fx();
    let g = f.row(&["-", "pipe_t0", "pipe_t0", "press"]);
    assert_eq!(
        f.run(&g, &TagMap::default(), p(1)),
        Err(Skipped::NoEndpoint(p(1)))
    );
    let mut g = f.row(&["chest", "pipe_t0", "pipe_t0", "press"]);
    g.0.insert(BlockPos::new(1, 1, 0), f.id("press"));
    assert_eq!(
        f.run(&g, &TagMap::default(), p(1)),
        Err(Skipped::Ambiguous(p(1)))
    );
    let ring = [(0, 0), (1, 0), (1, 1), (0, 1)];
    let g = Grid(
        ring.iter()
            .map(|&(x, y)| (BlockPos::new(x, y, 0), f.id("pipe_t0")))
            .collect(),
    );
    assert_eq!(f.run(&g, &TagMap::default(), p(0)), Err(Skipped::Loop));
}

#[test]
fn a_single_cell_between_two_endpoints_is_a_run() {
    let f = fx();
    let g = f.row(&["chest", "pipe_t0", "press"]);
    let c = f.run(&g, &TagMap::default(), p(1)).unwrap();
    assert_eq!((c.source, c.target, c.cells.len()), (p(0), p(2), 1));
    let g = f.row(&["chest", "pipe_t0"]);
    assert_eq!(
        f.run(&g, &TagMap::default(), p(1)),
        Err(Skipped::NoEndpoint(p(1)))
    );
}

#[test]
fn a_seed_that_is_not_a_conduit_is_refused() {
    let f = fx();
    let g = f.row(&["chest", "pipe_t0", "press"]);
    assert_eq!(
        f.run(&g, &TagMap::default(), p(0)),
        Err(Skipped::NotConduit)
    );
}

#[test]
fn direction_is_replaceable() {
    struct Backwards;
    impl Direction for Backwards {
        fn source_is_first(&self, _: BlockPos, _: BlockPos, _: bool, _: bool) -> bool {
            false
        }
    }
    let f = fx();
    let g = f.row(&["chest", "pipe_t0", "pipe_t0", "press"]);
    let endpoints = [f.id("chest"), f.id("press")];
    let ends = BlockKinds {
        world: &g,
        endpoints: &endpoints,
        containers: &[],
    };
    let c = scan(&g, &f.blocks, &TagMap::default(), &ends, &Backwards, p(1)).unwrap();
    assert_eq!((c.source, c.cells[0]), (p(3), p(2)));
}

/// 扫一条 `len` 格的直管，取三次里最快的一次耗时。
fn scan_time(len: i32) -> std::time::Duration {
    let f = fx();
    let mut names = vec!["chest"];
    names.extend(std::iter::repeat_n("pipe_t0", len as usize));
    names.push("press");
    let g = f.row(&names);
    (0..3)
        .map(|_| {
            let t = std::time::Instant::now();
            let c = f.run(&g, &TagMap::default(), p(len / 2)).unwrap();
            let took = t.elapsed();
            assert_eq!(c.cells.len(), len as usize);
            assert_eq!((c.source, c.target), (p(0), p(len + 1)));
            took
        })
        .min()
        .unwrap()
}

/// 只比两种长度的耗时之比，与机器快慢无关：线性约 4 倍，平方约 16 倍。
#[test]
fn a_very_long_run_scans_in_linear_time() {
    let (short, long) = (scan_time(10_000), scan_time(40_000));
    assert!(
        long < short * 8,
        "长度 4 倍，耗时超过 8 倍：1 万格 {short:?}，4 万格 {long:?}"
    );
}
