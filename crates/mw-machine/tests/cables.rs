use mw_machine::*;
use mw_power::*;
use mw_world::{coord, BlockDef, BlockId, BlockPos, Chunk, ChunkPos, Registry, World, AIR};

const ORE: u32 = 1;
const PLATE: u32 = 2;

fn pos(x: i32) -> BlockPos {
    BlockPos::new(coord(x), 0, 0)
}

#[test]
fn cables_wire_a_machine_and_a_cut_pauses_it() {
    let mut reg = Registry::new();
    let wire = reg.register(BlockDef::solid("base:wire", 1)).unwrap();
    let press = reg.register(BlockDef::solid("base:press", 2)).unwrap();
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    world.drain_events();

    let mut cables = CableMap::default();
    cables.register(
        wire,
        CableKind {
            rated_tier: 1,
            capacity: 60,
        },
    );
    let mut ents = BlockEntities::default();
    ents.register(
        press,
        MachineKind {
            tier: 1,
            slots: 1,
            width: 1,
            input_cap: 100,
            output_cap: 100,
            tanks_in: vec![],
            tanks_out: vec![],
        },
    );
    let mut spec = GridSpec {
        nodes: 0,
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

    // Source node 0 is the first cable at x=0; the press sits at x=3 beside the cable at x=2.
    for x in 0..3 {
        world.set_block(pos(x), wire);
    }
    world.set_block(pos(3), press);
    let events = world.drain_events();
    cables.apply(&world, &events);
    ents.sync(&mut plant, |_| 0, &events);
    let net = cables.network(&ents.positions());
    assert_eq!((net.nodes, net.links.len()), (3, 2));
    ents.rewire(&mut plant, &net);
    plant.grid_mut().set_source_node(0, 0);
    plant.grid_mut().set_free_output(0, 30);

    let id = ents.machine_at(pos(3)).unwrap();
    let recipe = Recipe {
        id: 1,
        min_tier: 0,
        inputs: vec![(ORE, 1)],
        outputs: vec![(PLATE, 1)],
        fluids: Default::default(),
        modes: vec![Mode {
            duration_ms: 2000,
            power: 20,
        }],
    };
    plant.machine_mut(id).insert(ORE, 2);
    plant.machine_mut(id).set_order(recipe, 2, 0).unwrap();
    plant.advance_to(1000).unwrap();
    assert_eq!(plant.machine(id).status(), Status::Running);

    // Break the middle cable: the press is cut off, keeps its progress.
    world.set_block(pos(1), BlockId(0));
    let events = world.drain_events();
    assert!(cables.apply(&world, &events));
    let net = cables.network(&ents.positions());
    ents.rewire(&mut plant, &net);
    plant.advance_to(3000).unwrap();
    let batches = plant.machine(id).batches();
    assert_eq!(batches[0].progress_ms, 1000);
    assert!(matches!(
        plant.machine(id).status(),
        Status::Paused(Wait::Status(TermStatus::NoSupply))
    ));

    // Mend it: the batch resumes where it stopped.
    world.set_block(pos(1), wire);
    let events = world.drain_events();
    cables.apply(&world, &events);
    ents.rewire(&mut plant, &cables.network(&ents.positions()));
    plant.advance_to(4000).unwrap();
    assert_eq!(plant.machine(id).output.count(PLATE), 1);
}

#[test]
fn tiered_cable_names_are_looked_up_by_name() {
    use mw_world::BlockRegistry;
    let mut reg = Registry::new();
    reg.register(BlockDef::solid("base:cable", 1)).unwrap();
    reg.register(BlockDef::solid("base:cable_t3", 2)).unwrap();
    reg.register(BlockDef::solid("base:cable_t9", 3)).unwrap();
    reg.register(BlockDef::solid("base:stone", 4)).unwrap();
    let mut cables = CableMap::default();
    // Bare name, t3; t9 is out of range and stone is not a cable.
    assert_eq!(cables.register_tiers(&reg), 2);
    assert!(reg.lookup("base:cable_t3").is_some());
    assert_eq!(TIER_CAPACITY[1], 60);
}

#[test]
fn unrelated_blocks_leave_the_network_alone() {
    let mut reg = Registry::new();
    let wire = reg.register(BlockDef::solid("base:wire", 1)).unwrap();
    let stone = reg.register(BlockDef::solid("base:stone", 2)).unwrap();
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    world.drain_events();
    let mut f = Factory::new(Plant::new(
        Grid::new(GridSpec::default()),
        Box::new(GreedyAllocator),
    ));
    f.cables.register(
        wire,
        CableKind {
            rated_tier: 1,
            capacity: 60,
        },
    );
    world.set_block(pos(0), wire);
    let events = world.drain_events();
    f.on_events(&world, &events);
    let before = f.plant.grid().spec().nodes;
    world.set_block(pos(5), stone);
    let events = world.drain_events();
    assert!(f.on_events(&world, &events).is_empty());
    assert_eq!(f.plant.grid().spec().nodes, before);
    assert_eq!(f.cables.len(), 1);
}
