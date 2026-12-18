use mw_machine::*;
use mw_power::*;
use mw_world::{BlockDef, BlockId, BlockPos, BlockRegistry, Registry, World};

#[test]
fn placing_and_breaking_machine_blocks() {
    let mut reg = Registry::new();
    let mut def = BlockDef::solid("base:press", 1);
    def.usable = true;
    let press = reg.register(def).unwrap();
    let mut world = World::new();
    world.insert_chunk(
        mw_world::ChunkPos { x: 0, y: 0, z: 0 },
        mw_world::Chunk::filled(mw_world::AIR),
    );
    let mut spec = GridSpec {
        nodes: 1,
        ..Default::default()
    };
    let port = Port {
        node: 0,
        tier: 1,
        width: 1,
        seq: 0,
    };
    spec.sources.push(Source {
        port,
        kind: SourceKind::Free,
        priority: 1,
        max_output: 30,
    });
    let mut plant = Plant::new(Grid::new(spec), Box::new(GreedyAllocator));
    let mut ents = BlockEntities::default();
    let kind = MachineKind {
        tier: 1,
        slots: 1,
        width: 1,
        input_cap: 100,
        output_cap: 100,
        tanks_in: vec![],
        tanks_out: vec![],
    };
    ents.register(press, kind);
    assert!(reg.is_usable(press));
    let pos = BlockPos { x: 1, y: 2, z: 3 };
    world.drain_events();
    world.set_block(pos, press);
    let events = world.drain_events();
    assert!(ents.sync(&mut plant, |_| 0, &events).is_empty());
    let id = ents.machine_at(pos).expect("machine placed");
    plant.machine_mut(id).insert(5, 7);
    // A running batch's inputs come back too.
    let recipe = Recipe {
        id: 1,
        min_tier: 0,
        inputs: vec![(5, 3)],
        outputs: vec![(6, 3)],
        fluids: Default::default(),
        modes: vec![Mode {
            duration_ms: 1000,
            power: 10,
        }],
    };
    plant.machine_mut(id).set_order(recipe, 1, 0).unwrap();
    plant.grid_mut().set_free_output(0, 30);
    plant.advance_to(500).unwrap();
    world.set_block(pos, BlockId(0));
    let events = world.drain_events();
    let dropped = ents.sync(&mut plant, |_| 0, &events);
    assert_eq!(
        dropped,
        vec![Dropped {
            pos,
            items: vec![(5, 7)],
            fluids: vec![],
        }]
    );
    assert_eq!(ents.machine_at(pos), None);
}
