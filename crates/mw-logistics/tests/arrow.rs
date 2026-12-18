//! Player-set flow arrows decide a run's direction.

use mw_logistics::arrow::{Arrows, WithArrows};
use mw_logistics::conduit::ConduitBlocks;
use mw_logistics::net::{scan, BlockKinds, Chain, Skipped};
use mw_logistics::tag::TagMap;
use mw_world::{register_machine_blocks, BlockAccess, BlockId, BlockPos, BlockRegistry, Registry};
use std::collections::HashMap;

struct Grid(HashMap<BlockPos, BlockId>);
impl BlockAccess for Grid {
    fn block(&self, p: BlockPos) -> Option<BlockId> {
        self.0.get(&p).copied()
    }
}

fn p(x: i32) -> BlockPos {
    BlockPos::new(x, 0, 0)
}

/// press, three pipes, chest along x.
fn run(arrows: &Arrows) -> Result<Chain, Skipped> {
    let mut reg = Registry::new();
    register_machine_blocks(&mut reg).unwrap();
    let id = |n: &str| reg.lookup(&format!("base:{n}")).unwrap();
    let names = ["press", "pipe_t0", "pipe_t0", "pipe_t0", "chest"];
    let g = Grid(
        names
            .iter()
            .enumerate()
            .map(|(i, n)| (p(i as i32), id(n)))
            .collect(),
    );
    let blocks = ConduitBlocks::from_registry(&reg);
    let endpoints = [id("chest"), id("press")];
    let containers = [id("chest")];
    let ends = BlockKinds {
        world: &g,
        endpoints: &endpoints,
        containers: &containers,
    };
    scan(
        &g,
        &blocks,
        &TagMap::default(),
        &ends,
        &WithArrows(arrows),
        p(2),
    )
}

#[test]
fn without_arrows_the_chest_is_the_source() {
    let c = run(&Arrows::default()).unwrap();
    assert_eq!((c.source, c.target), (p(4), p(0)));
}

#[test]
fn one_arrow_sends_the_machine_output_into_the_chest() {
    let mut a = Arrows::default();
    assert!(a.set(p(2), p(3)));
    let c = run(&a).unwrap();
    assert_eq!((c.source, c.target), (p(0), p(4)));
    assert_eq!(c.cells, vec![p(1), p(2), p(3)]);
}

#[test]
fn an_arrow_into_the_last_endpoint_or_the_first_works_too() {
    let mut a = Arrows::default();
    a.set(p(3), p(4));
    assert_eq!(run(&a).unwrap().source, p(0));
    let mut a = Arrows::default();
    a.set(p(1), p(0));
    assert_eq!(run(&a).unwrap().source, p(4));
}

#[test]
fn arrows_that_disagree_stop_the_run() {
    let mut a = Arrows::default();
    a.set(p(1), p(2));
    a.set(p(3), p(2));
    assert!(matches!(run(&a), Err(Skipped::ArrowConflict(_))));
}

#[test]
fn an_arrow_pointing_off_the_run_stops_it() {
    let mut a = Arrows::default();
    a.set(p(2), BlockPos::new(2, 1, 0));
    assert!(matches!(run(&a), Err(Skipped::ArrowConflict(_))));
}

#[test]
fn only_neighbours_are_legal_and_arrows_round_trip() {
    let mut a = Arrows::default();
    assert!(!a.set(p(0), p(2)));
    assert!(!a.set(p(0), p(0)));
    assert!(a.set(p(0), p(1)));
    assert!(!a.set(p(0), p(1)), "同一个箭头再设一次不算变化");
    a.set(BlockPos::new(-3, 4, 5), BlockPos::new(-3, 4, 6));
    assert_eq!(Arrows::decode(&a.encode()), Ok(a.clone()));
    assert!(Arrows::decode(&[1, 9, 0, 0, 0]).is_err());
    assert!(a.clear(p(0)) && !a.clear(p(0)));
}
