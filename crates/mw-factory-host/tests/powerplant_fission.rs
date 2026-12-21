//! 裂变堆芯（单机与服务端共用 `FactoryState`）：7×7 堆壳围着 5×5 堆芯井，井里放燃料棒、慢化块、散热片，
//! 左右两个三档能量口把电放进缓冲。
//!
//! 手算（规则库 `mw_reactor::fission`）：满功率时一根燃料棒出 20 + 10×相邻燃料棒数 + 5×相邻慢化块数 单位/秒。
//! - 井中心单独一根：20 单位/秒，十秒 200,000 毫单位；没有散热片，每毫秒堆壳加 12×12×2 = 288 个 1/24 毫热，
//!   十秒后堆壳热量 288×10,000÷24 = 120,000 毫热，远低于降功率线 4,800,000；
//! - 中心 (2,2) 与右邻 (2,3) 两根相邻，左邻 (2,1) 放慢化块：前者 20+10+5 = 35，后者 20+10 = 30，
//!   合计 65 单位/秒，十秒 650,000 毫单位。

use mw_factory_host::FactoryState;
use mw_mod_logistics::site::Containers;
use mw_save::DirStore;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

const O: BlockPos = BlockPos::new(8, 6, 4);

fn at(d: [i32; 3]) -> BlockPos {
    O.offset(d)
}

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
            for y in -1..=1 {
                for z in 0..=6 {
                    let ring = x.abs() == 3 || z == 0 || z == 6;
                    if (y == -1 || ring)
                        && [x, y, z] != [0, 0, 0]
                        && !(x.abs() == 3 && y == 0 && z == 3)
                    {
                        self.put([x, y, z], "fission_core_casing_t3");
                    }
                }
            }
        }
        for x in [-3, 3] {
            for z in [0, 6] {
                self.put([x, 2, z], "fission_core_casing_t3");
            }
        }
        self.put([0, 0, 0], "fission_core_controller_t3");
        self.put([3, 0, 3], "port_energy_t3");
        self.put([-3, 0, 3], "port_energy_t3");
        self.flush();
    }

    fn well(&mut self, row: i32, col: i32, name: &str) {
        self.put([col - 2, 0, row + 1], name);
        self.flush();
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
}

fn single(step_ms: u64) -> u64 {
    let mut s = Site::open(None);
    s.build();
    assert_eq!(s.state.powerplants.count(), 1);
    s.state.advance(50).unwrap();
    s.well(2, 2, "fission_fuel_rod");
    s.run(step_ms, 10_000);
    s.buffered()
}

#[test]
fn one_rod_in_the_well_gives_twenty_units_a_second() {
    assert_eq!(single(50), 200_000);
}

#[test]
fn the_ledger_does_not_depend_on_the_step() {
    let fine = single(10);
    assert_eq!(single(50), fine);
    assert_eq!(single(250), fine);
    assert_eq!(single(1000), fine);
}

#[test]
fn neighbours_and_moderators_raise_the_output() {
    let mut s = Site::open(None);
    s.build();
    s.state.advance(50).unwrap();
    s.well(2, 2, "fission_fuel_rod");
    s.well(2, 3, "fission_fuel_rod");
    s.well(2, 1, "fission_moderator");
    s.run(50, 10_000);
    assert_eq!(s.buffered(), 650_000);
}

#[test]
fn an_empty_well_gives_nothing_and_breaking_the_casing_stops_the_plant() {
    let mut s = Site::open(None);
    s.build();
    s.run(50, 5_000);
    assert_eq!(s.buffered(), 0);
    s.well(2, 2, "fission_fuel_rod");
    s.run(50, 1_000);
    assert!(s.buffered() > 0);
    s.world.set_block(at([1, -1, 1]), AIR);
    s.flush();
    assert_eq!(s.state.powerplants.count(), 0);
}

#[test]
fn a_rod_replaced_in_the_well_starts_fresh() {
    let mut s = Site::open(None);
    s.build();
    s.state.advance(50).unwrap();
    s.well(2, 2, "fission_fuel_rod");
    s.run(50, 10_000);
    let life = |s: &Site| {
        let ps = &s.state.powerplants;
        assert_eq!(ps.count(), 1);
        ps.fission_life(at([0, 0, 0]), 2, 2).unwrap()
    };
    // 十秒满功率烧掉 2×10,000 个半毫秒。
    assert_eq!(life(&s), 14_400_000 - 20_000);
    s.well(2, 2, "fission_fuel_rod");
    assert_eq!(life(&s), 14_380_000, "放同一个方块不是重放，寿命照旧");
    s.world.set_block(at([0, 0, 3]), AIR);
    s.flush();
    s.well(2, 2, "fission_fuel_rod");
    assert_eq!(life(&s), 14_400_000, "拆掉再放一根，寿命重新计");
}
