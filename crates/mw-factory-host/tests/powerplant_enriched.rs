//! 富集燃料堆（单机与服务端共用 `FactoryState`）：富集液进燃料口，冷却液进冷却液口，废液出废液口，
//! 三个四档能量口把电放进缓冲。
//!
//! 手算（规则库 `mw_reactor::enriched`）：一档富集液每微升 600 毫单位；每 100 毫单位耗 1 微升冷却液；
//! 废液与烧掉的燃料同体积。三个四档口各 810 单位/秒，合计 2,430 单位/秒，缓冲各放 10 秒，合计 24,300,000 毫单位，
//! 恰好是十秒满出力的量。烧满需燃料 24,300,000 ÷ 600 = 40,500 微升，冷却液 243,000 微升，废液 40,500 微升；
//! 口里的罐按整毫升计，抽走 40 毫升燃料、243 毫升冷却液，放进 40 毫升废液，余下的零头记在欠账里。

use mw_factory_host::FactoryState;
use mw_mod_logistics::site::Containers;
use mw_save::DirStore;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

const O: BlockPos = BlockPos::new(2, 4, 8);

fn at(d: [i32; 3]) -> BlockPos {
    O.offset(d)
}

const COOLANT: [i32; 3] = [-1, 0, 1];
const BOOSTER: [i32; 3] = [1, 0, 1];
const WASTE: [i32; 3] = [0, -1, 1];
const FUEL: [i32; 3] = [0, 1, 1];

struct Site {
    reg: Registry,
    world: World,
    state: FactoryState,
    chests: Containers,
    now: u64,
}

impl Site {
    fn open(store: Option<&mut DirStore>) -> Self {
        let mut reg = Registry::new();
        mw_machine::register_machine_blocks(&mut reg).unwrap();
        mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
        mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
        for name in mw_mod_structure::KILN_BLOCKS {
            reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
        }
        let (items, recipes) = mw_content::default_items().unwrap();
        let (state, now) = FactoryState::open(&reg, items, &recipes, 1, store).unwrap();
        let mut world = World::new();
        world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
        world.drain_events();
        let chests = Containers::new(&reg, 64);
        Self {
            reg,
            world,
            state,
            chests,
            now,
        }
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

    fn build(&mut self) {
        for x in -1..=1 {
            for y in -1..=1 {
                for z in 0..=2 {
                    if (x, y, z) != (0, 0, 1) {
                        self.put([x, y, z], "enriched_reactor_casing_t4");
                    }
                }
            }
        }
        for x in [-1, 1] {
            for z in [0, 2] {
                self.put([x, 2, z], "enriched_reactor_casing_t4");
            }
        }
        self.put([0, 0, 0], "enriched_reactor_controller_t4");
        self.put(COOLANT, "reactor_coolant_port_t4");
        self.put(BOOSTER, "reactor_booster_port_t4");
        self.put(WASTE, "reactor_waste_port_t4");
        self.put(FUEL, "port_fluid_in_t1");
        for x in -1..=1 {
            self.put([x, 0, 2], "port_energy_t4");
        }
        self.flush();
    }

    fn pour(&mut self, d: [i32; 3], fluid: &str, ml: u32) {
        let id = self.state.industry.shop.fluid_id(fluid).unwrap();
        self.state
            .industry
            .with_machine(at(d), |m| {
                m.tanks_in[0].write().unwrap().fill(id, ml).unwrap();
            })
            .unwrap();
    }

    fn tank(&self, d: [i32; 3], out: bool) -> u64 {
        let read = |m: &mw_machine::Machine| {
            let t = if out { &m.tanks_out[0] } else { &m.tanks_in[0] };
            t.read()
                .unwrap()
                .contents()
                .map_or(0, |(_, n)| u64::from(n))
        };
        self.state.industry.read_machine(at(d), read).unwrap()
    }

    fn run(&mut self, step_ms: u64, ms: u64) {
        for _ in 0..ms / step_ms {
            self.state.advance(step_ms).unwrap();
            self.now += step_ms;
        }
    }

    fn buffered(&self) -> u64 {
        let grid = self.state.industry.shop.factory.plant.grid();
        (0..grid.spec().sources.len()).map(|i| grid.fuel(i)).sum()
    }

    fn ledger(&self) -> [u64; 4] {
        [
            self.buffered(),
            self.tank(FUEL, false),
            self.tank(COOLANT, false),
            self.tank(WASTE, true),
        ]
    }

    fn start(&mut self) {
        self.build();
        assert_eq!(self.state.powerplants.count(), 1);
        self.state.advance(50).unwrap();
        self.pour(FUEL, "enriched_fuel_t1", 1_000);
        self.pour(COOLANT, "reactor_coolant", 8_000);
    }
}

fn burn(step_ms: u64) -> [u64; 4] {
    let mut s = Site::open(None);
    s.start();
    s.run(step_ms, 10_000);
    s.ledger()
}

#[test]
fn a_formed_reactor_fills_the_buffer_and_burns_fuel_and_coolant() {
    assert_eq!(burn(50), [24_300_000, 960, 7_757, 40]);
}

#[test]
fn the_ledger_does_not_depend_on_the_step() {
    let fine = burn(10);
    assert_eq!(burn(50), fine);
    assert_eq!(burn(250), fine);
    assert_eq!(burn(1000), fine);
}

#[test]
fn a_full_buffer_stops_the_reactor_and_it_burns_nothing_more() {
    let mut s = Site::open(None);
    s.start();
    s.run(50, 10_000);
    let at_full = s.ledger();
    s.run(50, 30_000);
    assert_eq!(s.ledger(), at_full, "缓冲满了就不烧燃料、不产废液");
}

#[test]
fn no_coolant_or_no_fuel_means_no_power() {
    let mut s = Site::open(None);
    s.build();
    s.state.advance(50).unwrap();
    s.pour(FUEL, "enriched_fuel_t1", 1_000);
    s.run(50, 5_000);
    assert_eq!(s.buffered(), 0, "没有冷却液不发电");
    let mut t = Site::open(None);
    t.build();
    t.state.advance(50).unwrap();
    t.pour(COOLANT, "reactor_coolant", 1_000);
    t.run(50, 5_000);
    assert_eq!(t.buffered(), 0, "没有燃料不发电");
}
