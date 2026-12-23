//! 砖砌锅炉：进料口烧煤、进水口进水、出汽口出蒸汽，接上汽轮机就能发电（单机与服务端共用 `FactoryState`）。
//!
//! 手算（三个火箱）：额定 180 毫升/秒，冷炉 100 秒升到满温，期间满耗 120,000 毫热/秒。
//! 升温中第 t 秒累计出汽 0.9·t² 毫升：20 秒出 360，用水 360；耗热 2,400,000 毫热，
//! 一块煤 1,000,000 毫热，所以从进料口取走 3 块。

use mw_factory_host::FactoryState;
use mw_mod_logistics::site::Containers;
use mw_mod_powerplant::{PlantPart, PlantStatus, Stall};
use mw_save::{ChunkStore, DirStore};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, WorldEvent, AIR};

const O: BlockPos = BlockPos::new(8, 6, 1);
const FUEL: [i32; 3] = [0, 0, 2];
const WATER: [i32; 3] = [-1, 1, 2];
const STEAM: [i32; 3] = [0, 1, 2];
/// 汽轮机背对锅炉，进汽口隔一节管子正对出汽口。
const TURBINE: [i32; 3] = [0, 1, 9];

fn at(d: [i32; 3]) -> BlockPos {
    O.offset(d)
}

struct Site {
    reg: Registry,
    world: World,
    state: FactoryState,
    chests: Containers,
}

impl Site {
    fn open(store: Option<&mut DirStore>, world: World) -> Self {
        let mut reg = Registry::new();
        mw_machine::register_machine_blocks(&mut reg).unwrap();
        mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
        mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
        for name in mw_mod_structure::KILN_BLOCKS {
            reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
        }
        let (items, recipes) = mw_content::default_items().unwrap();
        let (state, _) = FactoryState::open(&reg, items, &recipes, 1, store).unwrap();
        let chests = Containers::new(&reg, 64);
        Self {
            reg,
            world,
            state,
            chests,
        }
    }

    fn new() -> Self {
        let mut world = World::new();
        world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
        world.drain_events();
        Self::open(None, world)
    }

    fn flush(&mut self) {
        let events = self.world.drain_events();
        assert!(self
            .state
            .on_events(&self.world, &events, &mut self.chests)
            .is_empty());
    }

    fn put(&mut self, d: [i32; 3], name: &str) {
        let id = self.reg.lookup(&format!("base:{name}")).unwrap();
        self.world.set_block(at(d), id);
    }

    fn boiler(&mut self) {
        for x in -1..=1 {
            for y in 0..=1 {
                for z in 0..=2 {
                    self.put([x, y, z], "shell_t1");
                }
            }
            self.put([x, 0, 1], "boiler_firebox_t2");
            self.put([x, 1, 1], "boiler_water_tank_t2");
        }
        self.put([0, 0, 0], "boiler_brick_controller_t2");
        self.put(FUEL, "port_item_in");
        self.put(WATER, "port_fluid_in_t1");
        self.put(STEAM, "port_fluid_out_t1");
        self.flush();
        assert_eq!(self.state.powerplants.count(), 1);
        // 第一次推进才接上口、开容量。
        self.state.advance(100).unwrap();
    }

    fn coal(&mut self, n: u32) {
        let coal = self.state.industry.items().id("coal").unwrap().0;
        let put = |m: &mut mw_machine::Machine| m.input.insert(coal, n);
        self.state.industry.with_machine(at(FUEL), put).unwrap();
    }

    fn coal_left(&self) -> u32 {
        let coal = self.state.industry.items().id("coal").unwrap().0;
        let read = |m: &mw_machine::Machine| m.input.count(coal);
        self.state.industry.read_machine(at(FUEL), read).unwrap()
    }

    fn water(&mut self, ml: u32) {
        let water = self.state.industry.shop.fluid_id("water").unwrap();
        self.state
            .industry
            .with_machine(at(WATER), |m| {
                m.tanks_in[0].write().unwrap().fill(water, ml).unwrap()
            })
            .unwrap();
    }

    fn tank(&self, d: [i32; 3]) -> u32 {
        let read = |m: &mw_machine::Machine| {
            m.tanks_in
                .iter()
                .chain(&m.tanks_out)
                .filter_map(|t| t.read().unwrap().contents())
                .map(|(_, n)| n)
                .sum()
        };
        self.state.industry.read_machine(at(d), read).unwrap()
    }

    fn run(&mut self, step_ms: u64, ms: u64) {
        for _ in 0..ms / step_ms {
            self.state.advance(step_ms).unwrap();
        }
    }

    fn status(&self) -> PlantStatus {
        self.state.powerplants.status(at([0, 0, 0])).unwrap()
    }
}

#[test]
fn coal_and_water_make_the_hand_computed_steam_at_any_step() {
    for step in [50, 1_000] {
        let mut s = Site::new();
        s.boiler();
        s.coal(10);
        s.water(2_000);
        s.run(step, 20_000);
        assert_eq!(s.tank(STEAM), 360, "步长 {step}");
        assert_eq!(s.tank(WATER), 1_640, "步长 {step}");
        assert_eq!(s.coal_left(), 7, "步长 {step}");
        assert_eq!(s.status(), PlantStatus::Running);
    }
}

#[test]
fn it_says_what_is_missing() {
    let mut s = Site::new();
    s.boiler();
    assert_eq!(s.status(), PlantStatus::Idle(Some(Stall::NoWater)));
    s.water(100);
    assert_eq!(s.status(), PlantStatus::Idle(Some(Stall::NoFuel)));
    s.put([0, 0, 1], "shell_t1");
    s.flush();
    s.state.advance(100).unwrap();
    assert_eq!(
        s.status(),
        PlantStatus::Idle(Some(Stall::MissingPart(PlantPart::BoilerFirebox)))
    );
}

#[test]
fn a_reloaded_boiler_keeps_its_heat() {
    let dir = std::env::temp_dir().join(format!("mw-boiler-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut s = Site::new();
    let mut store = DirStore::create(&dir, &s.reg, Default::default()).unwrap();
    s.boiler();
    s.coal(10);
    s.water(2_000);
    s.run(100, 10_000);
    store.begin_batch();
    assert!(s.state.save_domains(&mut store).is_empty());
    store.flush().unwrap();
    let mut back = Site::open(Some(&mut store), World::new());
    back.world = s.world;
    back.state.align(10_100, &mut store).unwrap();
    let events = [WorldEvent::ChunkLoaded(ChunkPos::new(0, 0, 0))];
    back.state.on_events(&back.world, &events, &mut back.chests);
    assert_eq!(back.state.powerplants.count(), 1);
    back.run(100, 10_000);
    assert_eq!(back.tank(STEAM), 360);
    assert_eq!(back.coal_left(), 7);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn boiler_steam_drives_the_turbine() {
    let mut s = Site::new();
    s.boiler();
    for x in -1..=1 {
        for y in 0..=2 {
            for z in 4..=9 {
                if !(x == 0 && y == 1 && (5..=8).contains(&z)) {
                    s.put([x, y, z], "shell_t1");
                }
            }
        }
    }
    s.put(TURBINE, "turbine_controller_t3");
    s.put([0, 1, 4], "turbine_steam_inlet_t3");
    s.put([0, 0, 6], "turbine_condensate_outlet_t3");
    s.put([-1, 1, 6], "port_energy_t3");
    s.put([1, 1, 6], "port_energy_t3");
    s.put([0, 1, 3], "fluid_pipe_t3");
    s.flush();
    assert_eq!(s.state.powerplants.count(), 2);
    s.state.advance(100).unwrap();
    let rotor = s.state.industry.items().id("turbine_rotor_iron").unwrap().0;
    let put = |m: &mut mw_machine::Machine| m.input.insert(rotor, 1);
    s.state.industry.with_machine(at(TURBINE), put).unwrap();
    s.coal(64);
    s.water(2_000);
    s.run(100, 60_000);
    let grid = s.state.industry.shop.factory.plant.grid();
    let power: u64 = (0..grid.spec().sources.len()).map(|i| grid.fuel(i)).sum();
    assert!(power > 0, "汽轮机没有发电");
}
