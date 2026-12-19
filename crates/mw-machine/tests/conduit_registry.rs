//! 检查默认方块登记与物流规则的对接，物流规则无须反向依赖机器。

use mw_logistics::conduit::{block_name, ConduitBlocks, Family};
use mw_logistics::route::{Router, ShortestPath};
use mw_logistics::voxel::WorldTopology;
use mw_machine::register_machine_blocks;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, Registry};
use std::collections::HashMap;

struct Grid(HashMap<BlockPos, BlockId>);
impl BlockAccess for Grid {
    fn block(&self, p: BlockPos) -> Option<BlockId> {
        self.0.get(&p).copied()
    }
}

fn registry() -> Registry {
    let mut reg = Registry::new();
    register_machine_blocks(&mut reg).unwrap();
    reg
}

#[test]
fn every_tier_of_every_family_is_read_back_with_its_tier() {
    let reg = registry();
    let blocks = ConduitBlocks::from_registry(&reg);
    for f in Family::ALL {
        for t in 0..=7 {
            let id = reg.lookup(&block_name(f, t)).unwrap();
            assert_eq!(blocks.get(id), Some((f, t)));
        }
        // 8 suffixed tiers plus the unsuffixed alias block.
        assert_eq!(blocks.ids(f).len(), 9, "{f:?}");
    }
}

#[test]
fn item_pipe_ids_route_through_item_pipes_only() {
    let reg = registry();
    let blocks = ConduitBlocks::from_registry(&reg);
    let (p0, p5) = (
        reg.lookup("base:pipe_t0").unwrap(),
        reg.lookup("base:pipe_t5").unwrap(),
    );
    let fluid = reg.lookup("base:fluid_pipe_t2").unwrap();
    let cell = |x| BlockPos::new(x, 0, 0);
    let w = Grid(HashMap::from([
        (cell(0), p0),
        (cell(1), p5),
        (cell(2), fluid),
        (cell(3), p0),
    ]));
    let items = blocks.ids(Family::ItemPipe);
    let topo = WorldTopology {
        world: &w,
        conduits: &items,
    };
    // Mixed tiers connect, but the fluid pipe in between breaks an item route.
    assert!(ShortestPath.route(&topo, [0, 0, 0], [1, 0, 0]).is_some());
    assert_eq!(ShortestPath.route(&topo, [0, 0, 0], [3, 0, 0]), None);
    let fl = blocks.ids(Family::FluidPipe);
    let ftopo = WorldTopology {
        world: &w,
        conduits: &fl,
    };
    assert!(ftopo.is_conduit([2, 0, 0]) && !ftopo.is_conduit([1, 0, 0]));
}
