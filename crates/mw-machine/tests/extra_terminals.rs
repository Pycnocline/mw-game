//! Extra terminals registered by a host module join the network build, so a
//! local cable edit away from them still hits and one next to them rebuilds.

use mw_machine::{CableKind, Factory, Plant};
use mw_power::{FlowAllocator, Grid, GridSpec};
use mw_world::{coord, BlockId, BlockPos, Chunk, Face, World, AIR};

const WIRE: BlockId = BlockId(1);

fn at(x: i32, z: i32) -> BlockPos {
    BlockPos::new(coord(x), 15, coord(z))
}

struct Site {
    world: World,
    factory: Factory,
    ring: Vec<BlockPos>,
}

impl Site {
    fn new() -> Self {
        let mut world = World::new();
        let mut factory = Factory::new(Plant::new(
            Grid::new(GridSpec::default()),
            Box::new(FlowAllocator),
        ));
        factory.cables.register(
            WIRE,
            CableKind {
                rated_tier: 3,
                capacity: 900,
            },
        );
        let mut ring = Vec::new();
        for x in -3i32..=3 {
            for z in -2i32..=2 {
                if x.abs() == 3 || z.abs() == 2 {
                    ring.push(at(x, z));
                }
                for p in [at(x, z), at(x, z).neighbor(Face::PosY)] {
                    if !world.is_loaded(p.chunk()) {
                        world.insert_chunk(p.chunk(), Chunk::default());
                    }
                }
            }
        }
        world.drain_events();
        for &p in &ring {
            world.set_block(p, WIRE);
        }
        let events = world.drain_events();
        factory.on_events(&world, &events);
        Self {
            world,
            factory,
            ring,
        }
    }

    fn edit(&mut self, pos: BlockPos, block: BlockId) {
        self.world.set_block(pos, block);
        let events = self.world.drain_events();
        self.factory.on_events(&self.world, &events);
    }

    fn index_of(&self, p: BlockPos) -> Option<usize> {
        self.ring.iter().position(|&q| q == p)
    }
}

#[test]
fn extra_terminals_keep_local_edits_hitting_unless_adjacent() {
    let mut site = Site::new();
    // 宿主（如温控炉）登记的额外端子，贴在 (0,2) 这格电缆上方。
    let extra = at(0, 2).neighbor(Face::PosY);
    site.factory.set_extra_terminals(&[extra]);
    assert_eq!(
        site.factory.extra_terminal_node(extra),
        site.index_of(at(0, 2))
    );
    // 同一集合再登记一次不重建：远处的一格断线仍走局部改线，其余槽位不变。
    site.factory.set_extra_terminals(&[extra]);
    site.edit(at(-1, -2), AIR);
    for (i, &q) in site.ring.iter().enumerate() {
        let present = q != at(-1, -2);
        assert_eq!(site.factory.cable_node(q), present.then_some(i));
    }
    assert_eq!(
        site.factory.extra_terminal_node(extra),
        site.index_of(at(0, 2))
    );
    site.edit(at(-1, -2), WIRE);
    // 断开紧贴额外端子的那格电缆不能走局部改线：整网重建，端子换到独立节点。
    site.edit(at(0, 2), AIR);
    let node = site.factory.extra_terminal_node(extra).unwrap();
    assert!(
        node >= site.ring.len() - 1,
        "端子应落到独立节点，实际 {node}"
    );
    // 清空集合会重建一次，端子不再有节点。
    site.factory.set_extra_terminals(&[]);
    assert_eq!(site.factory.extra_terminal_node(extra), None);
}
