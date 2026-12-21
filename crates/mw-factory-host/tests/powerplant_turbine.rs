//! 大型汽轮机（单机与服务端共用 `FactoryState`）：控制器里放叶轮，进汽口给蒸汽，冷凝水出口收水，
//! 两个三档能量口把电放进电网缓冲。
//!
//! 手算（铁叶轮）：最佳进汽 F = 200 毫升/秒，峰值效率 700‰；进汽阀默认设 F，此时效率 = 700‰。
//! 每毫秒进汽 0.2 毫升，每毫升按 效率/2 毫单位出电：200 毫升/秒 × 700/2 = 70,000 毫单位/秒（70 单位/秒），
//! 低于两口合计 540 单位/秒，所以不受口限制。十秒进汽 2,000 毫升，出电 700,000 毫单位，
//! 冷凝水按 9/10 排出 1,800 毫升。罐里先装 3,000 毫升蒸汽，十秒后剩 1,000。
//!
//! 进汽阀设定：设 100 毫升/秒，十秒进汽 1,000，罐剩 2,000，冷凝水 900；设 1,000 超过铁叶轮上限
//! 1.5F = 300 毫升/秒，按 300 截断，十秒进汽 3,000，罐空，冷凝水 2,700。

use mw_factory_host::FactoryState;
use mw_mod_logistics::site::Containers;
use mw_save::DirStore;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

const O: BlockPos = BlockPos::new(2, 4, 8);

fn at(d: [i32; 3]) -> BlockPos {
    O.offset(d)
}

const INLET: [i32; 3] = [0, 0, 5];
const OUTLET: [i32; 3] = [0, -1, 3];
const CONTROLLER: [i32; 3] = [0, 0, 0];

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

    fn build(&mut self, rotor: bool) {
        for x in -1..=1 {
            for y in -1..=1 {
                for z in 0..=5 {
                    let inside = x == 0 && y == 0 && (1..=4).contains(&z);
                    if (x, y, z) != (0, 0, 0) && !inside && !(x == 0 && y == 0 && z == 5) {
                        self.put([x, y, z], "shell_t1");
                    }
                }
            }
        }
        self.put(CONTROLLER, "turbine_controller_t3");
        self.put(INLET, "turbine_steam_inlet_t3");
        self.put(OUTLET, "turbine_condensate_outlet_t3");
        self.put([-1, 0, 3], "port_energy_t3");
        self.put([1, 0, 3], "port_energy_t3");
        self.flush();
        if rotor {
            let id = self
                .state
                .industry
                .items()
                .id("turbine_rotor_iron")
                .unwrap()
                .0;
            let put = |m: &mut mw_machine::Machine| m.input.insert(id, 1);
            assert_eq!(
                self.state.industry.with_machine(at(CONTROLLER), put),
                Some(1)
            );
        }
    }

    fn fluid(&self, key: &str) -> u32 {
        self.state.industry.shop.fluid_id(key).unwrap()
    }

    fn steam(&mut self, ml: u64) {
        let steam = self.fluid("steam");
        self.state
            .industry
            .with_machine(at(INLET), |m| {
                m.tanks_in[0]
                    .write()
                    .unwrap()
                    .fill(steam, ml as u32)
                    .unwrap();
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

    fn ledger(&self) -> [u64; 3] {
        [
            self.buffered(),
            self.tank(INLET, false),
            self.tank(OUTLET, true),
        ]
    }
}

fn spin(step_ms: u64) -> [u64; 3] {
    let mut s = Site::open(None);
    s.build(true);
    assert_eq!(s.state.powerplants.count(), 1);
    s.state.advance(50).unwrap();
    s.steam(3_000);
    s.run(step_ms, 10_000);
    s.ledger()
}

#[test]
fn a_formed_turbine_turns_steam_into_buffered_power_and_condensate() {
    assert_eq!(spin(50), [700_000, 1_000, 1_800]);
}

#[test]
fn the_ledger_does_not_depend_on_the_step() {
    let fine = spin(10);
    assert_eq!(spin(50), fine);
    assert_eq!(spin(250), fine);
    assert_eq!(spin(1000), fine);
}

#[test]
fn the_rotor_is_consumed_when_fitted_and_without_one_nothing_turns() {
    let mut s = Site::open(None);
    s.build(true);
    s.state.advance(50).unwrap();
    s.steam(500);
    s.run(50, 1_000);
    let rotor = s.state.industry.items().id("turbine_rotor_iron").unwrap().0;
    let left = |s: &Site| {
        s.state
            .industry
            .read_machine(at(CONTROLLER), |m| m.input.count(rotor))
            .unwrap()
    };
    assert_eq!(left(&s), 0, "装上时消耗一件叶轮");
    let mut bare = Site::open(None);
    bare.build(false);
    bare.state.advance(50).unwrap();
    bare.steam(500);
    bare.run(50, 10_000);
    assert_eq!(bare.ledger(), [0, 500, 0], "没有叶轮就不进汽不发电");
}

#[test]
fn a_full_buffer_stops_the_turbine_and_keeps_the_steam() {
    let mut s = Site::open(None);
    s.build(true);
    s.state.advance(50).unwrap();
    // 罐只装得下 8,000 毫升，每毫升蒸汽出 350 毫单位：第一罐 2,800,000 烧完，第二罐只能再进 2,600,000。
    s.steam(8_000);
    s.run(50, 45_000);
    assert_eq!(s.ledger(), [2_800_000, 0, 7_200]);
    s.steam(8_000);
    // 冷凝水罐也只有 8,000 毫升，先把第一罐的水放掉，免得先被水堵住。
    s.state
        .industry
        .with_machine(at(OUTLET), |m| {
            m.tanks_out[0].write().unwrap().drain(7_200).unwrap();
        })
        .unwrap();
    s.run(50, 45_000);
    let [fuel, steam, _] = s.ledger();
    assert_eq!(fuel, 5_400_000, "缓冲各 10 秒满额，合计 5,400,000");
    assert_eq!(
        steam,
        8_000 - 2_600_000 / 350,
        "7428 毫升进汽后缓冲满，剩 572 毫升留在口里"
    );
}

fn spin_valve(ml_s: u64, step_ms: u64) -> [u64; 2] {
    let mut s = Site::open(None);
    s.build(true);
    s.state.advance(50).unwrap();
    assert!(s.state.powerplants.set_valve(at(CONTROLLER), ml_s));
    s.steam(3_000);
    s.run(step_ms, 10_000);
    [s.tank(INLET, false), s.tank(OUTLET, true)]
}

#[test]
fn the_valve_setting_limits_the_steam_and_is_capped_by_the_rotor() {
    assert_eq!(spin_valve(100, 50), [2_000, 900]);
    assert_eq!(spin_valve(100, 1000), [2_000, 900]);
    assert_eq!(spin_valve(1_000, 50), [0, 2_700]);
}

#[test]
fn only_a_turbine_controller_accepts_a_valve_setting() {
    use mw_mod_factory::{valve_item, FactoryRead};
    let mut s = Site::open(None);
    s.build(true);
    s.state.advance(50).unwrap();
    let view = mw_factory_host::FactoryView::new(&s.state, 0);
    let abs = |d: [i32; 3]| {
        let p = at(d);
        [p.x, p.y, p.z]
    };
    let spec = valve_item(100);
    assert!(view.configurable(abs(CONTROLLER), &spec));
    assert!(!view.configurable(abs(INLET), &spec));
    assert!(!s.state.powerplants.set_valve(at(INLET), 100));
}

#[test]
fn the_machine_window_shows_the_valve_once_a_rotor_is_fitted() {
    let mut s = Site::open(None);
    s.build(true);
    assert_eq!(
        s.state.machine_window(at(CONTROLLER), 0).unwrap().valve,
        None
    );
    s.state.advance(50).unwrap();
    s.steam(500);
    s.run(50, 1_000);
    let valve = |s: &Site| s.state.machine_window(at(CONTROLLER), 0).unwrap().valve;
    // 铁叶轮 F = 200，默认阀 200，上限 1.5F = 300（毫升/秒）。
    assert_eq!(valve(&s), Some((200, 200, 300)));
    assert!(s.state.powerplants.set_valve(at(CONTROLLER), 1_000));
    assert_eq!(valve(&s), Some((300, 200, 300)));
}
