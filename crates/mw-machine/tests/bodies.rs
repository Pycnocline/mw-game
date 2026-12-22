//! 占好几格的机器：任意一格都查得到、接得上电，转向不丢东西，拆掉不留痕迹。

use mw_machine::*;
use mw_power::*;
use mw_world::{
    body, BlockAccess, BlockDef, BlockId, BlockPos, Chunk, ChunkPos, Registry, World, AIR,
};

const CELLS: [[i32; 3]; 2] = [[1, 0, 0], [0, 2, 0]];
const HOME: BlockPos = BlockPos { x: 5, y: 2, z: 5 };

struct Site {
    reg: Registry,
    world: World,
    factory: Factory,
    wire: BlockId,
    mill: BlockId,
}

impl Site {
    fn new() -> Self {
        let mut reg = Registry::new();
        let wire = reg.register(BlockDef::solid("base:cable", 1)).unwrap();
        let def = BlockDef::solid("base:mill", 2);
        let mill = reg.register_body(def, &CELLS).unwrap();
        let grid = Grid::new(GridSpec::default());
        let mut factory = Factory::new(Plant::new(grid, Box::new(FlowAllocator)));
        factory.cables.register_tiers(&reg);
        let kind = MachineKind {
            tier: 0,
            slots: 1,
            width: 1,
            input_cap: 100,
            output_cap: 100,
            tanks_in: vec![],
            tanks_out: vec![],
        };
        factory.machines.register(mill, kind);
        factory.register_bodies(&reg);
        let mut world = World::new();
        world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
        world.drain_events();
        Self {
            reg,
            world,
            factory,
            wire,
            mill,
        }
    }

    /// 放一格，再像宿主那样收拾占位格，返回退回的东西。
    fn set(&mut self, at: BlockPos, block: BlockId) -> Vec<Dropped> {
        self.world.set_block_with(at, block, &self.reg);
        let mut out = Vec::new();
        loop {
            let events = self.world.drain_events();
            if events.is_empty() {
                return out;
            }
            body::mend(&mut self.world, &self.reg, &events);
            out.extend(self.factory.on_events(&self.world, &events));
        }
    }

    fn id(&self, at: BlockPos) -> Option<usize> {
        self.factory.machines.machine_at(at)
    }
}

#[test]
fn every_cell_is_the_same_machine() {
    let mut s = Site::new();
    s.set(HOME, s.mill);
    let id = s.id(HOME).unwrap();
    for off in CELLS {
        assert_eq!(s.id(HOME.offset(off)), Some(id));
        assert_eq!(s.factory.machines.home(HOME.offset(off)), HOME);
    }
    assert_eq!(s.id(HOME.offset([0, 1, 0])), None, "中间空着的格子不算");
    assert_eq!(s.factory.machines.positions(), [HOME], "只登记一台");
}

#[test]
fn a_cable_on_any_cell_powers_it() {
    // 分别挨着主格、旁边那格的远端、顶上那格。
    for at in [[-1, 0, 0], [2, 0, 0], [0, 3, 0], [1, 2, 0]] {
        for wire_first in [true, false] {
            let mut s = Site::new();
            let wire = HOME.offset(at);
            if wire_first {
                s.set(wire, s.wire);
                s.set(HOME, s.mill);
            } else {
                s.set(HOME, s.mill);
                s.set(wire, s.wire);
            }
            let node = s.factory.plant.machine(s.id(HOME).unwrap()).node();
            assert_eq!(Some(node), s.factory.cable_node(wire), "{at:?}");
        }
    }
}

#[test]
fn turning_keeps_the_stock_and_breaking_returns_it() {
    let mut s = Site::new();
    s.set(HOME, s.mill);
    let id = s.id(HOME).unwrap();
    s.factory.plant.machine_mut(id).insert(5, 7);
    let south = BlockId(s.mill.0 + 2);
    assert!(s.set(HOME, south).is_empty());
    assert_eq!(s.id(HOME.offset([1, 0, 0])), None);
    assert!(s.id(HOME.offset([-1, 0, 0])).is_some());
    let dropped = s.set(HOME.offset([0, 2, 0]), AIR);
    assert_eq!(dropped.len(), 1);
    assert_eq!(
        (dropped[0].pos, &dropped[0].items[..]),
        (HOME, &[(5, 7)][..])
    );
    for off in [[0, 0, 0], [-1, 0, 0], [0, 2, 0]] {
        assert_eq!(s.id(HOME.offset(off)), None);
        assert_eq!(s.world.block(HOME.offset(off)), Some(AIR));
    }
}
