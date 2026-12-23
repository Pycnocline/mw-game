use mw_coord::Coord;
use mw_logistics::route::{Router, ShortestPath};
use mw_logistics::voxel::WorldTopology;
use mw_world::{BlockAccess, BlockId, BlockPos};
use std::collections::HashMap;

struct Grid(HashMap<BlockPos, BlockId>);
impl BlockAccess for Grid {
    fn block(&self, p: BlockPos) -> Option<BlockId> {
        self.0.get(&p).copied()
    }
}

const PIPE: BlockId = BlockId(7);

fn grid(cells: &[[Coord; 3]]) -> Grid {
    Grid(
        cells
            .iter()
            .map(|c| (BlockPos::new(c[0], c[1], c[2]), PIPE))
            .collect(),
    )
}

#[test]
fn route_follows_placed_pipes_and_breaks_when_one_is_removed() {
    let line: Vec<_> = (0..4).map(|x| [x, 0, 0]).collect();
    let w = grid(&line);
    let t = WorldTopology {
        world: &w,
        conduits: &[PIPE],
    };
    assert_eq!(
        ShortestPath.route(&t, [0, 0, 0], [3, 0, 0]),
        Some(line.clone())
    );

    let mut gap = line;
    gap.remove(2);
    let w = grid(&gap);
    let t = WorldTopology {
        world: &w,
        conduits: &[PIPE],
    };
    assert_eq!(ShortestPath.route(&t, [0, 0, 0], [3, 0, 0]), None);
}

#[test]
fn other_blocks_and_unloaded_cells_are_not_conduits() {
    let mut w = grid(&[[0, 0, 0], [1, 0, 0]]);
    w.0.insert(BlockPos::new(2, 0, 0), BlockId(1));
    let t = WorldTopology {
        world: &w,
        conduits: &[PIPE],
    };
    assert_eq!(ShortestPath.route(&t, [0, 0, 0], [2, 0, 0]), None);
}
