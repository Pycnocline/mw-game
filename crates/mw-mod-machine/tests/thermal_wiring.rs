//! With a furnace in place, thermal wiring must not discard the layout that
//! lets a single cable break or repair take the local path.

use mw_machine::{CableKind, Factory, Plant};
use mw_mod_machine::ThermalSite;
use mw_power::{FlowAllocator, Grid, GridSpec};
use mw_world::{BlockDef, BlockId, BlockPos, BlockRegistry, Chunk, Face, Registry, World, AIR};

fn at(x: i32, z: i32) -> BlockPos {
    BlockPos::new(x, 15, z)
}

struct Site {
    world: World,
    factory: Factory,
    thermal: ThermalSite,
    ring: Vec<BlockPos>,
    wire: BlockId,
}

impl Site {
    fn new() -> Self {
        let mut reg = Registry::new();
        for (i, n) in ["wire", "smelting_furnace_t1"].iter().enumerate() {
            reg.register(BlockDef::solid(&format!("base:{n}"), i as u32 + 1))
                .unwrap();
        }
        let wire = reg.lookup("base:wire").unwrap();
        let furnace = reg.lookup("base:smelting_furnace_t1").unwrap();
        let mut factory = Factory::new(Plant::new(
            Grid::new(GridSpec::default()),
            Box::new(FlowAllocator),
        ));
        factory.cables.register(
            wire,
            CableKind {
                rated_tier: 3,
                capacity: 900,
            },
        );
        let thermal = ThermalSite::install(&mut factory, &reg);
        let mut world = World::new();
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
            world.set_block(p, wire);
        }
        // 熔炉贴在 (0,2) 这格电缆上方，它的端子就是自己的位置。
        world.set_block(at(0, 2).neighbor(Face::PosY), furnace);
        let mut site = Site {
            world,
            factory,
            thermal,
            ring,
            wire,
        };
        site.step();
        site
    }

    fn step(&mut self) {
        let events = self.world.drain_events();
        self.factory.on_events(&self.world, &events);
        self.thermal
            .apply(&mut self.factory, &self.world, &events, |_| false);
    }

    fn edit(&mut self, pos: BlockPos, block: BlockId) {
        self.world.set_block(pos, block);
        self.step();
    }

    fn assert_slots(&self, missing: Option<BlockPos>) {
        for (i, &q) in self.ring.iter().enumerate() {
            let present = Some(q) != missing;
            assert_eq!(self.factory.cable_node(q), present.then_some(i), "{q:?}");
        }
    }
}

#[test]
fn local_cable_edits_still_hit_with_a_furnace_in_place() {
    let mut site = Site::new();
    site.assert_slots(None);
    let nodes = site.factory.plant.grid().spec().nodes;
    let (a, b) = (at(-1, -2), at(1, -2));
    let wire = site.wire;
    // 不相干的方块变化不能打乱接线。
    site.edit(at(2, 0).neighbor(Face::PosY), AIR);
    site.assert_slots(None);
    // 断开、修复、再断开远离熔炉的电缆：每一步都走局部改线，其余槽位编号不变。
    site.edit(a, AIR);
    site.assert_slots(Some(a));
    site.edit(a, wire);
    site.assert_slots(None);
    site.edit(b, AIR);
    site.assert_slots(Some(b));
    assert_eq!(site.factory.plant.grid().spec().nodes, nodes);
}
