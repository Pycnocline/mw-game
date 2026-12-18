use mw_logistics::belt::{Line, Segment};
use mw_logistics::conduit::ConduitBlocks;
use mw_logistics::labeler::Labeler;
use mw_logistics::route::{Arbiter, Router, ShortestPath};
use mw_logistics::store::{Chest, ItemStore};
use mw_logistics::tag::{PriorityArbiter, TagMap, TagRules, TagTable, TaggedTopology};
use mw_logistics::Stack;
use mw_world::{register_machine_blocks, BlockAccess, BlockId, BlockPos, BlockRegistry, Registry};
use std::collections::HashMap;

struct Grid(HashMap<BlockPos, BlockId>);
impl BlockAccess for Grid {
    fn block(&self, p: BlockPos) -> Option<BlockId> {
        self.0.get(&p).copied()
    }
}

struct Fixture {
    reg: Registry,
    blocks: ConduitBlocks,
}

fn fixture() -> Fixture {
    let mut reg = Registry::new();
    register_machine_blocks(&mut reg).unwrap();
    let blocks = ConduitBlocks::from_registry(&reg);
    Fixture { reg, blocks }
}

fn p(x: i32) -> BlockPos {
    BlockPos::new(x, 0, 0)
}

fn row(f: &Fixture, names: &[&str]) -> Grid {
    Grid(
        names
            .iter()
            .enumerate()
            .map(|(i, n)| (p(i as i32), f.reg.lookup(&format!("base:{n}")).unwrap()))
            .collect(),
    )
}

fn route(f: &Fixture, g: &Grid, tags: &TagMap, from: i32, to: i32) -> bool {
    let chest = [f.reg.lookup("base:chest").unwrap()];
    let topo = TaggedTopology {
        world: g,
        blocks: &f.blocks,
        tags,
        endpoints: &chest,
        origin: [from, 0, 0],
    };
    ShortestPath
        .route(&topo, [from, 0, 0], [to, 0, 0])
        .is_some()
}

#[test]
fn a_differently_tagged_cell_cuts_the_line() {
    let f = fixture();
    let g = row(&f, &["pipe_t0"; 5]);
    let mut tags = TagMap::default();
    tags.set(p(2), 3);
    assert!(!route(&f, &g, &tags, 0, 4));
    assert!(route(&f, &g, &tags, 0, 1));
    tags.set(p(2), 0);
    assert!(route(&f, &g, &tags, 0, 4));
}

#[test]
fn an_endpoint_takes_either_line_but_never_joins_them() {
    let f = fixture();
    let g = row(&f, &["pipe_t0", "pipe_t0", "chest", "pipe_t0", "pipe_t0"]);
    let mut tags = TagMap::default();
    for x in [0, 1] {
        tags.set(p(x), 1);
    }
    for x in [3, 4] {
        tags.set(p(x), 2);
    }
    assert!(route(&f, &g, &tags, 0, 2), "left line into the chest");
    assert!(route(&f, &g, &tags, 2, 4), "chest out on the right line");
    assert!(
        !route(&f, &g, &tags, 0, 4),
        "no direct path across the chest"
    );
}

#[test]
fn network_sweep_stops_at_other_tags_and_families() {
    let f = fixture();
    let g = row(
        &f,
        &[
            "pipe_t0",
            "pipe_t0",
            "pipe_t0",
            "fluid_pipe_t0",
            "pipe_t0",
            "pipe_t0",
        ],
    );
    let lab = Labeler {
        world: &g,
        blocks: &f.blocks,
    };
    let mut tags = TagMap::default();
    assert_eq!(
        lab.tag_network(&mut tags, p(0), 5),
        3,
        "stops at the fluid pipe"
    );
    assert_eq!([0, 1, 2, 3, 4].map(|x| tags.tag_at(p(x))), [5, 5, 5, 0, 0]);
    tags.set(p(1), 7);
    // From cell 2 only its own group (tag 5, just cells 0 and 2 apart by the 7) counts.
    assert_eq!(lab.tag_network(&mut tags, p(2), 9), 1);
    assert_eq!([0, 1, 2].map(|x| tags.tag_at(p(x))), [5, 7, 9]);
    // The long all-zero run on the other side.
    assert_eq!(lab.tag_network(&mut tags, p(5), 4), 2);
}

#[test]
fn drag_tags_the_family_it_started_on_and_pick_reads_it_back() {
    let f = fixture();
    let g = row(
        &f,
        &["pipe_t0", "pipe_t1", "fluid_pipe_t0", "pipe_t2", "chest"],
    );
    let lab = Labeler {
        world: &g,
        blocks: &f.blocks,
    };
    let mut tags = TagMap::default();
    let path: Vec<_> = (0..5).map(p).collect();
    assert_eq!(lab.tag_line(&mut tags, &path, 6), 3);
    assert_eq!([0, 1, 2, 3, 4].map(|x| tags.tag_at(p(x))), [6, 6, 0, 6, 0]);
    assert_eq!(lab.pick(&tags, p(1)), Some(6));
    assert_eq!(lab.pick(&tags, p(4)), None, "a chest has no tag");
    assert_eq!(lab.tag_cell(&mut tags, p(4), 2), 0);
}

#[test]
fn filter_and_priority() {
    let mut table = TagTable::default();
    assert!(table.set(
        4,
        TagRules {
            filter: vec![1],
            priority: 0
        }
    ));
    assert!(!table.set(
        5,
        TagRules {
            filter: vec![1, 2, 3, 4, 5, 6, 7],
            priority: 0
        }
    ));
    assert!(table.accepts(4, 1) && !table.accepts(4, 2) && table.accepts(77, 2));
    table.set(
        8,
        TagRules {
            filter: vec![],
            priority: 2,
        },
    );
    let mut arb = PriorityArbiter {
        table,
        rotation: Default::default(),
    };
    assert_eq!(
        (0..3).map(|_| arb.pick(&[8, 9])).collect::<Vec<_>>(),
        [8, 8, 8]
    );
    assert_eq!(arb.pick(&[9]), 9);
}

#[test]
fn retagging_a_cell_never_loses_cargo_in_the_pipe() {
    let mut line = Line::new(vec![Segment::NORMAL; 3]);
    let mut src = Chest::new(2, 64);
    src.give(Stack { item: 1, count: 4 });
    let mut dst = Chest::new(2, 64);
    line.advance(1_500, &mut src, &mut dst);
    assert_eq!(line.in_transit(), 4);
    let f = fixture();
    let g = row(&f, &["pipe_t0"; 3]);
    let mut tags = TagMap::default();
    tags.set(p(1), 9); // cuts the route; the packet in the line is untouched
    assert!(!route(&f, &g, &tags, 0, 2));
    assert_eq!(line.in_transit(), 4);
    line.advance(10_000, &mut src, &mut dst);
    assert_eq!(src.total() + line.in_transit() + dst.total(), 4);
}

#[test]
fn tags_load_and_save_by_chunk_and_leave_with_the_block() {
    let mut tags = TagMap::default();
    tags.set(p(1), 3);
    tags.set(BlockPos::new(100, 0, 0), 4);
    let c = p(1).chunk();
    assert_eq!(tags.chunk_entries(c), vec![(p(1), 3)]);
    tags.remove(p(1));
    assert_eq!(tags.tag_at(p(1)), 0);
    tags.load_chunk(c, &[(p(2), 8), (p(3), 0)]);
    assert_eq!(tags.chunk_entries(c), vec![(p(2), 8)]);
    assert_eq!(tags.tag_at(BlockPos::new(100, 0, 0)), 4);
}
