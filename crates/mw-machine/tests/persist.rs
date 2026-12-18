use mw_machine::*;
use mw_power::*;
use mw_save::Persist;
use mw_world::{BlockDef, BlockId, BlockPos, Chunk, ChunkPos, Registry, World, AIR};

const ORE: u32 = 1;
const PLATE: u32 = 2;
const COAL: u32 = 7;

struct Names;

impl ItemNames for Names {
    fn name(&self, id: ItemId) -> Option<String> {
        match id {
            ORE => Some("ore".into()),
            PLATE => Some("plate".into()),
            COAL => Some("coal".into()),
            _ => None,
        }
    }
    fn id(&self, name: &str) -> Option<ItemId> {
        [("ore", ORE), ("plate", PLATE), ("coal", COAL)]
            .iter()
            .find(|(n, _)| *n == name)
            .map(|p| p.1)
    }
}

struct Rig {
    world: World,
    factory: Factory,
    press: BlockId,
    burner: BlockId,
    bank: BlockId,
    wire: BlockId,
}

fn rig() -> Rig {
    let mut reg = Registry::new();
    let mut def = |n: &str, t| reg.register(BlockDef::solid(n, t)).unwrap();
    let (press, burner, bank, wire) = (
        def("base:press", 1),
        def("base:burner", 2),
        def("base:bank", 3),
        def("base:wire", 4),
    );
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    world.drain_events();
    let mut factory = Factory::new(Plant::new(
        Grid::new(GridSpec::default()),
        Box::new(GreedyAllocator),
    ));
    factory.cables.register(
        wire,
        CableKind {
            rated_tier: 1,
            capacity: 60,
        },
    );
    factory.machines.register(
        press,
        MachineKind {
            tier: 1,
            slots: 2,
            width: 1,
            input_cap: 100,
            output_cap: 100,
        },
    );
    factory.power.register_generator(
        burner,
        GeneratorKind {
            tier: 1,
            width: 1,
            max_output: 50,
            priority: 1,
            fuel: Some(FuelSpec {
                tank: 100_000,
                values: vec![(COAL, 4_000)],
            }),
        },
    );
    factory.power.register_storage(
        bank,
        StorageKind {
            tier: 1,
            width: 1,
            capacity: 50_000,
            leak: 0,
            charge: ChargeMode::Any,
            priority: 1,
        },
    );
    Rig {
        world,
        factory,
        press,
        burner,
        bank,
        wire,
    }
}

impl Rig {
    fn place(&mut self, pos: BlockPos, block: BlockId) {
        self.world.set_block(pos, block);
        let events = self.world.drain_events();
        self.factory.on_events(&self.world, &events);
    }
}

fn p(x: i32) -> BlockPos {
    BlockPos::new(x, 0, 0)
}

fn recipe() -> Recipe {
    Recipe {
        id: 9,
        min_tier: 0,
        inputs: vec![(ORE, 3)],
        outputs: vec![(PLATE, 3)],
        fluids: Default::default(),
        modes: vec![Mode {
            duration_ms: 1000,
            power: 10,
        }],
    }
}

fn save(r: &mut Rig) -> (Vec<u8>, Vec<u8>) {
    let m = MachinesSave {
        factory: &mut r.factory,
        names: &Names,
    }
    .save_state();
    let e = PowerSave {
        factory: &mut r.factory,
    }
    .save_state();
    (m, e)
}

fn load(r: &mut Rig, m: &[u8], e: &[u8]) {
    MachinesSave {
        factory: &mut r.factory,
        names: &Names,
    }
    .load_state(m)
    .unwrap();
    PowerSave {
        factory: &mut r.factory,
    }
    .load_state(e)
    .unwrap();
}

#[test]
fn machine_with_a_running_batch_comes_back_exactly() {
    let mut a = rig();
    a.place(p(1), a.press);
    a.place(p(2), a.wire);
    a.place(p(3), a.burner);
    let id = a.factory.machines.machine_at(p(1)).unwrap();
    {
        let mut m = a.factory.plant.machine_mut(id);
        m.input.insert(ORE, 30);
        m.set_order(recipe(), 5, 0).unwrap();
    }
    a.factory.plant.grid_mut().add_fuel(0, 40_000);
    a.factory.tick_to(400).unwrap();
    let before = a.factory.plant.machine(id).capture();
    assert!(!before.batches.is_empty(), "batch should be mid-run");
    let (m, e) = save(&mut a);

    let mut b = rig();
    load(&mut b, &m, &e);
    b.place(p(1), b.press);
    b.place(p(2), b.wire);
    b.place(p(3), b.burner);
    let id2 = b.factory.machines.machine_at(p(1)).unwrap();
    assert_eq!(b.factory.plant.machine(id2).capture(), before);
}

#[test]
fn fuel_and_charge_survive() {
    let mut a = rig();
    a.place(p(3), a.burner);
    a.place(p(5), a.bank);
    a.factory.plant.grid_mut().add_fuel(0, 24_000);
    a.factory.plant.grid_mut().set_stored(0, 12_345);
    let (m, e) = save(&mut a);

    let mut b = rig();
    load(&mut b, &m, &e);
    b.place(p(3), b.burner);
    b.place(p(5), b.bank);
    assert_eq!(b.factory.plant.grid().fuel(0), 24_000);
    assert_eq!(b.factory.plant.grid().stored(0), 12_345);
}

#[test]
fn state_for_unloaded_blocks_is_kept_and_written_again() {
    let mut a = rig();
    a.place(p(1), a.press);
    let id = a.factory.machines.machine_at(p(1)).unwrap();
    a.factory.plant.machine_mut(id).input.insert(ORE, 11);
    let (m, e) = save(&mut a);

    let mut b = rig();
    load(&mut b, &m, &e);
    // The chunk never loads this session; saving again keeps the machine's stock.
    let (m2, e2) = save(&mut b);
    let mut c = rig();
    load(&mut c, &m2, &e2);
    c.place(p(1), c.press);
    let id = c.factory.machines.machine_at(p(1)).unwrap();
    assert_eq!(c.factory.plant.machine(id).input.count(ORE), 11);
}

#[test]
fn placing_a_different_block_discards_parked_state() {
    let mut a = rig();
    a.place(p(1), a.press);
    let id = a.factory.machines.machine_at(p(1)).unwrap();
    a.factory.plant.machine_mut(id).input.insert(ORE, 11);
    let (m, e) = save(&mut a);

    let mut b = rig();
    load(&mut b, &m, &e);
    b.place(p(1), b.burner);
    b.place(p(1), b.press);
    let id = b.factory.machines.machine_at(p(1)).unwrap();
    assert_eq!(b.factory.plant.machine(id).input.count(ORE), 0);
}

#[test]
fn unknown_items_are_dropped_and_bad_data_is_an_error() {
    let mut a = rig();
    a.place(p(1), a.press);
    let id = a.factory.machines.machine_at(p(1)).unwrap();
    {
        let mut m = a.factory.plant.machine_mut(id);
        m.input.insert(ORE, 4);
        m.input.insert(99, 5);
    }
    let (m, e) = save(&mut a);
    let mut b = rig();
    load(&mut b, &m, &e);
    b.place(p(1), b.press);
    let id = b.factory.machines.machine_at(p(1)).unwrap();
    assert_eq!(b.factory.plant.machine(id).input.count(ORE), 4);
    assert_eq!(b.factory.plant.machine(id).input.count(99), 0);

    let mut c = rig();
    let mut s = MachinesSave {
        factory: &mut c.factory,
        names: &Names,
    };
    assert!(s.load_state(&[1, 2, 3]).is_err());
    assert!(s.load_state(&m[..m.len() - 3]).is_err());
}
