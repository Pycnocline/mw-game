#![allow(dead_code)]

use mw_machine::*;
use mw_power::*;
use mw_save::Persist;
use mw_world::{coord, BlockDef, BlockId, BlockPos, Chunk, ChunkPos, Registry, World, AIR};

pub const ORE: u32 = 1;
pub const PLATE: u32 = 2;
pub const COAL: u32 = 7;

pub struct Names;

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

pub struct Rig {
    pub world: World,
    pub factory: Factory,
    pub press: BlockId,
    pub burner: BlockId,
    pub bank: BlockId,
    pub wire: BlockId,
}

pub fn rig() -> Rig {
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
            tanks_in: vec![4_000],
            tanks_out: vec![2_000],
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
            free: None,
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
    pub fn place(&mut self, pos: BlockPos, block: BlockId) {
        self.world.set_block(pos, block);
        let events = self.world.drain_events();
        self.factory.on_events(&self.world, &events);
    }
}

pub fn p(x: i32) -> BlockPos {
    BlockPos::new(coord(x), 0, 0)
}

pub fn recipe() -> Recipe {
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

pub fn save(r: &mut Rig) -> (Vec<u8>, Vec<u8>) {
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

pub fn load(r: &mut Rig, m: &[u8], e: &[u8]) {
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
