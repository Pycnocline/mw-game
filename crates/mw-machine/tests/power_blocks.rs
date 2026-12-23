use mw_machine::*;
use mw_power::*;
use mw_world::{coord, BlockDef, BlockId, BlockPos, Chunk, ChunkPos, Registry, World, AIR};

const COAL: u32 = 7;
const ORE: u32 = 1;
const PLATE: u32 = 2;

fn at(x: i32) -> BlockPos {
    BlockPos::new(coord(x), 0, 0)
}

struct Rig {
    world: World,
    cables: CableMap,
    ents: BlockEntities,
    power: PowerBlocks,
    plant: Plant,
    wire: BlockId,
    press: BlockId,
    burner: BlockId,
    bank: BlockId,
}

impl Rig {
    fn new() -> Self {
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
        let mut power = PowerBlocks::default();
        let fuel = FuelSpec {
            tank: 100_000,
            values: vec![(COAL, 4_000)],
        };
        let burner_kind = GeneratorKind {
            tier: 1,
            width: 1,
            max_output: 30,
            priority: 3,
            fuel: Some(fuel),
            free: None,
        };
        power.register_generator(burner, burner_kind);
        let bank_kind = StorageKind {
            tier: 1,
            width: 1,
            capacity: 100_000,
            leak: 0,
            charge: ChargeMode::Any,
            priority: 2,
        };
        power.register_storage(bank, bank_kind);
        let plant = Plant::new(Grid::new(GridSpec::default()), Box::new(GreedyAllocator));
        Self {
            world,
            cables,
            ents,
            power,
            plant,
            wire,
            press,
            burner,
            bank,
        }
    }

    fn place(&mut self, x: i32, id: BlockId) {
        self.world.set_block(at(x), id);
        let events = self.world.drain_events();
        self.cables.apply(&self.world, &events);
        let node = |_| 0;
        self.ents.sync(&mut self.plant, node, &events);
        self.power.sync(self.plant.grid_mut(), node, &events);
        let mut terminals = self.ents.positions();
        terminals.extend(self.power.positions());
        let net = self.cables.network(&terminals);
        self.ents.rewire(&mut self.plant, &net);
        self.power
            .rewire(self.plant.grid_mut(), &net, &Default::default());
    }
}

fn order() -> Recipe {
    Recipe {
        id: 1,
        min_tier: 0,
        inputs: vec![(ORE, 1)],
        outputs: vec![(PLATE, 1)],
        fluids: Default::default(),
        modes: vec![Mode {
            duration_ms: 2000,
            power: 20,
        }],
    }
}

#[test]
fn fuel_runs_a_press_until_the_tank_is_empty() {
    let mut r = Rig::new();
    for (x, id) in [(1, r.wire), (2, r.wire), (0, r.burner), (3, r.press)] {
        r.place(x, id);
    }
    let id = r.ents.machine_at(at(3)).unwrap();
    r.plant.machine_mut(id).insert(ORE, 2);
    r.plant.machine_mut(id).set_order(order(), 2, 0).unwrap();
    // No fuel yet: nothing runs.
    r.plant.advance_to(1000).unwrap();
    assert_eq!(r.plant.machine(id).batches().len(), 0);
    // 10 coal is 40 units: exactly one 2 s batch at 20 units/s.
    assert_eq!(r.power.insert_fuel(r.plant.grid_mut(), at(0), COAL, 10), 10);
    r.plant.advance_to(4000).unwrap();
    assert_eq!(r.plant.machine(id).output.count(PLATE), 1);
    let src = r.power.source_at(at(0)).unwrap();
    assert_eq!(r.plant.grid().fuel(src), 0);
    // The second batch waits for fuel and keeps its ore.
    assert_eq!(r.plant.machine(id).input.count(ORE), 1);
}

#[test]
fn tank_limits_fuel_and_breaking_a_generator_retires_it() {
    let mut r = Rig::new();
    r.place(1, r.wire);
    r.place(0, r.burner);
    assert_eq!(
        r.power.insert_fuel(r.plant.grid_mut(), at(0), COAL, 100),
        25
    );
    assert_eq!(r.power.insert_fuel(r.plant.grid_mut(), at(0), 99, 5), 0);
    r.place(0, BlockId(0));
    assert_eq!(r.power.source_at(at(0)), None);
    assert_eq!(r.plant.grid().spec().sources.len(), 1);
}

#[test]
fn storage_alone_powers_a_press() {
    let mut r = Rig::new();
    for (x, id) in [(1, r.wire), (2, r.wire), (0, r.bank), (3, r.press)] {
        r.place(x, id);
    }
    let bank = r.power.store_at(at(0)).unwrap();
    r.plant.grid_mut().set_stored(bank, 80_000);
    let id = r.ents.machine_at(at(3)).unwrap();
    r.plant.machine_mut(id).insert(ORE, 1);
    r.plant.machine_mut(id).set_order(order(), 1, 0).unwrap();
    r.plant.advance_to(2000).unwrap();
    assert_eq!(r.plant.machine(id).output.count(PLATE), 1);
    assert_eq!(r.plant.grid().stored(bank), 40_000);
}
