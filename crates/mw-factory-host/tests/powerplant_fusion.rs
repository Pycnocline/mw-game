//! 聚变环（单机与服务端共用 `FactoryState`）：环是电网里的负载。先从电网取电把缓冲充到启动能量，
//! 之后靠维持电力把甲、乙聚变料变成热等离子送进等离子口。
//!
//! 手算（一代环，规则库 `mw_reactor::fusion::RINGS[0]`）：启动能量 2,000,000,000 毫单位，两个五档口各申请
//! 2,430 单位/秒，电源是一台五档等离子涡轮控制器（上限 4,860 单位/秒），充满需 2,000,000,000 ÷ 4,860 ≈ 411.5 秒；
//! 运转后每批 2 秒用 10+10 毫升聚变料出 10 毫升热等离子，维持 2,000 单位/秒。每种料灌 100 毫升，能出 10 批共 100 毫升。

use mw_factory_host::FactoryState;
use mw_mod_logistics::site::Containers;
use mw_save::DirStore;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

const O: BlockPos = BlockPos::new(8, 4, 4);

fn at(d: [i32; 3]) -> BlockPos {
    O.offset(d)
}

const FUEL_A: [i32; 3] = [-3, 0, 3];
const FUEL_B: [i32; 3] = [3, 0, 3];
const PLASMA_OUT: [i32; 3] = [0, 0, 6];
const SOURCE_E: [i32; 3] = [2, 0, -1];
const SOURCE_W: [i32; 3] = [-2, 0, -1];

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
        for x in -3i32..=3 {
            for z in 0..=6 {
                let ring = x.abs() == 3 || z == 0 || z == 6;
                if ring && [x, 0, z] != [0, 0, 0] {
                    let corner = x.abs() == 3 && (z == 0 || z == 6);
                    let name = if corner {
                        "fusion_magnet_t5"
                    } else {
                        "fusion_ring_segment_t5"
                    };
                    self.put([x, 0, z], name);
                }
            }
        }
        // 上下两层外壳夹住等离子管。
        for x in -3i32..=3 {
            for z in 0..=6 {
                if x.abs() == 3 || z == 0 || z == 6 {
                    for y in [-1, 1] {
                        self.put([x, y, z], "shell_t5");
                    }
                }
            }
        }
        self.put([0, 0, 0], "fusion_ring_controller_t5");
        self.put(FUEL_A, "fusion_fuel_port_t5");
        self.put(FUEL_B, "fusion_fuel_port_t5");
        self.put(PLASMA_OUT, "fusion_plasma_port_t5");
        self.put([-1, 0, 0], "port_energy_t5");
        self.put([1, 0, 0], "port_energy_t5");
        // 电源：两个五档能量口外侧各接一段五档线缆，线缆旁各一台五档等离子涡轮控制器（单方块流体发电机）。
        for x in [-1, 1] {
            self.put([x, 0, -1], "cable_t5");
        }
        self.put(SOURCE_E, "plasma_turbine_controller_t5");
        self.put(SOURCE_W, "plasma_turbine_controller_t5");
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

    fn charge(&self) -> (u64, bool) {
        self.state.powerplants.fusion_charge(at([0, 0, 0])).unwrap()
    }

    fn start(&mut self) {
        self.build();
        assert_eq!(self.state.powerplants.count(), 1);
        self.pour(SOURCE_E, "hot_plasma", 20_000);
        self.pour(SOURCE_W, "hot_plasma", 20_000);
        self.pour(FUEL_A, "fusion_feed_a", 100);
        self.pour(FUEL_B, "fusion_feed_b", 100);
    }
}

fn spin(step_ms: u64, ms: u64) -> ((u64, bool), u64, u64) {
    let mut s = Site::open(None);
    s.start();
    s.run(step_ms, ms);
    (s.charge(), s.tank(PLASMA_OUT, true), s.tank(FUEL_A, false))
}

#[test]
fn the_ring_charges_from_the_grid_then_makes_plasma_from_feed() {
    // 300 秒时还在充电：两台电源各 2,430 单位/秒，共 4,860 × 300,000 毫秒 = 1,458,000,000 毫单位。
    assert_eq!(spin(1000, 300_000), ((1_458_000_000, false), 0, 100));
    // 第 411,523 毫秒越过启动线（2,000,000,000 ÷ 4,860 进一），缓冲 2,000,001,780（规则库的整数账），
    // 之后供电恰好等于维持功率，缓冲不再变；100 毫升聚变料出 10 批共 100 毫升热等离子，料用光。
    assert_eq!(spin(1000, 450_000), ((2_000_001_780, true), 100, 0));
}

#[test]
fn the_ledger_does_not_depend_on_the_step() {
    let fine = spin(250, 450_000);
    assert_eq!(fine, ((2_000_001_780, true), 100, 0));
    assert_eq!(spin(1000, 450_000), fine);
    assert_eq!(spin(5000, 450_000), fine);
}

#[test]
fn without_feed_the_ring_stays_hot_but_makes_nothing() {
    let mut s = Site::open(None);
    s.build();
    s.pour(SOURCE_E, "hot_plasma", 20_000);
    s.pour(SOURCE_W, "hot_plasma", 20_000);
    s.run(1000, 450_000);
    assert_eq!(s.charge(), (2_000_001_780, true));
    assert_eq!(s.tank(PLASMA_OUT, true), 0);
}

#[test]
fn without_a_source_the_ring_never_charges_and_breaking_it_drops_the_load() {
    let mut s = Site::open(None);
    s.start();
    s.state.industry.with_machine(at(SOURCE_E), |m| {
        m.tanks_in[0].write().unwrap().drain(20_000).unwrap()
    });
    s.state.industry.with_machine(at(SOURCE_W), |m| {
        m.tanks_in[0].write().unwrap().drain(20_000).unwrap()
    });
    s.run(1000, 60_000);
    assert_eq!(s.charge(), (0, false), "电源没燃料，环一点电也取不到");
    s.world.set_block(at([2, 0, 0]), AIR);
    s.flush();
    assert_eq!(s.state.powerplants.count(), 0);
}

#[test]
fn a_ring_with_the_wrong_tier_magnet_never_draws_power() {
    let mut s = Site::open(None);
    s.start();
    s.put([3, 0, 6], "fusion_magnet_t6");
    s.flush();
    assert_eq!(s.state.powerplants.count(), 1, "结构仍成形");
    s.run(1000, 60_000);
    assert_eq!(s.charge(), (0, false));
    s.put([3, 0, 6], "fusion_magnet_t5");
    s.flush();
    s.run(1000, 60_000);
    assert!(s.charge().0 > 0);
}
