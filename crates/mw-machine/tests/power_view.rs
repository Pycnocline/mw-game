//! Window models: what a generator and a battery show while a press runs.
use mw_machine::*;
use mw_power::*;
use mw_world::{coord, BlockDef, BlockPos, Chunk, ChunkPos, Registry, World, AIR};

const COAL: u32 = 7;
const ORE: u32 = 1;
const PLATE: u32 = 2;

fn p(x: i32, y: i32) -> BlockPos {
    BlockPos::new(coord(x), coord(y), 0)
}

fn rig(batch_power: Power) -> (Factory, BlockPos, BlockPos) {
    let mut reg = Registry::new();
    let mut def = |n: &str, t| reg.register(BlockDef::solid(n, t)).unwrap();
    let (wire, press, burner, bank) = (
        def("base:wire", 1),
        def("base:press", 2),
        def("base:burner", 3),
        def("base:bank", 4),
    );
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
    f.machines.register(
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
    f.power.register_generator(
        burner,
        GeneratorKind {
            tier: 1,
            width: 1,
            max_output: 30,
            priority: 3,
            fuel: Some(FuelSpec {
                tank: 100_000,
                values: vec![(COAL, 40_000)],
            }),
            free: None,
        },
    );
    f.power.register_storage(
        bank,
        StorageKind {
            tier: 1,
            width: 1,
            capacity: 100_000,
            leak: 0,
            charge: ChargeMode::Any,
            priority: 2,
        },
    );
    for (pos, b) in [
        (p(1, 0), wire),
        (p(0, 0), burner),
        (p(2, 0), bank),
        (p(1, 1), press),
    ] {
        world.set_block(pos, b);
    }
    let events = world.drain_events();
    f.on_events(&world, &events);
    let id = f.machines.machine_at(p(1, 1)).unwrap();
    let recipe = Recipe {
        id: 1,
        min_tier: 0,
        inputs: vec![(ORE, 1)],
        outputs: vec![(PLATE, 1)],
        fluids: Default::default(),
        modes: vec![Mode {
            duration_ms: 10_000,
            power: batch_power,
        }],
    };
    f.plant.machine_mut(id).insert(ORE, 1);
    f.plant.machine_mut(id).set_order(recipe, 1, 0).unwrap();
    (f, p(0, 0), p(2, 0))
}

#[test]
fn an_idle_generator_shows_its_tank_and_how_long_it_lasts() {
    let (mut f, gen, _) = rig(10);
    assert_eq!(f.power.insert_fuel(f.plant.grid_mut(), gen, COAL, 2), 2);
    let v = f.generator_view(gen).unwrap();
    assert_eq!((v.fuel, v.fuel_cap, v.output), (80_000, 100_000, 0));
    assert_eq!(v.fuel_items, vec![(COAL, 40_000)]);
    // Nothing is drawing: the estimate is at full output, 80,000 / 30.
    assert_eq!(v.runs_for_ms, Some(80_000 / 30));
}

#[test]
fn a_running_generator_and_a_charging_battery_show_their_rates() {
    let (mut f, gen, bank) = rig(10);
    f.power.insert_fuel(f.plant.grid_mut(), gen, COAL, 2);
    f.tick_to(2_000).unwrap();
    let g = f.generator_view(gen).unwrap();
    assert!(g.output >= 10, "{g:?}");
    assert!(g.fuel < 80_000);
    let b = f.storage_view(bank).unwrap();
    assert_eq!(b.trend, Trend::Charging);
    assert!(b.stored > 0 && b.eta_ms.is_some(), "{b:?}");
    assert_eq!(b.capacity, 100_000);
}

#[test]
fn blocks_that_are_not_terminals_have_no_view() {
    let (f, gen, bank) = rig(10);
    assert!(f.storage_view(gen).is_none());
    assert!(f.generator_view(bank).is_none());
    assert!(f.generator_view(p(9, 9)).is_none());
}
