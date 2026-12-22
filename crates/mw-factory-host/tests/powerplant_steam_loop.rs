//! 堆芯蒸汽口与汽轮机连成一条发电线（单机与服务端共用 `FactoryState`）。
//!
//! 手算：密集布局四根燃料棒加八块散热片，满功率 160 单位/秒，散热片带不走的热 64 热/秒。
//! 蒸汽口上限 100 热/秒，所以全部拿走；每热 2 毫升，即 128 毫升/秒，用掉等量的水。
//! - 进水口灌 2,000 毫升：10 秒出汽 1,280、剩水 720，发电 1,600,000 毫单位；
//! - 2,000 ÷ 128 = 15.625 秒用完水，之后热进堆壳，再 75 秒到降功率线，即第 90.625 秒降功率；
//! - 没装蒸汽口时第 75 秒降功率，水一滴不用；
//! - 接上铁叶轮汽轮机、冷凝水流回进水口：汽轮机每用 10 毫升汽回 9 毫升水，其余全在口和管里，
//!   所以任何时候 水＋汽 = 2,000 −（汽轮机用汽量的一成）；一分钟造汽 7,680 毫升，远多于最初的水。

use mw_factory_host::FactoryState;
use mw_mod_logistics::site::Containers;
use mw_save::DirStore;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

const O: BlockPos = BlockPos::new(8, 6, 1);
/// 进水口、蒸汽口、汽轮机各处，都相对堆芯控制器。
const WATER: [i32; 3] = [0, 0, 6];
const STEAM: [i32; 3] = [-2, 0, 6];
const TURBINE: [i32; 3] = [-2, 0, 13];
const INLET: [i32; 3] = [-2, 0, 8];
const OUTLET: [i32; 3] = [-2, -1, 10];
/// 冷凝水管。没有箭头的管子从坐标小的一端流向大的一端，所以汽轮机摆在 x 较小的一侧。
const RETURN: [[i32; 3]; 8] = [
    [-2, -2, 10],
    [-1, -2, 10],
    [0, -2, 10],
    [0, -2, 9],
    [0, -2, 8],
    [0, -2, 7],
    [0, -1, 7],
    [0, 0, 7],
];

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
    fn open(store: Option<&mut DirStore>) -> Self {
        let mut reg = Registry::new();
        mw_machine::register_machine_blocks(&mut reg).unwrap();
        mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
        mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
        for name in mw_mod_structure::KILN_BLOCKS {
            reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
        }
        let (items, recipes) = mw_content::default_items().unwrap();
        let (state, _) = FactoryState::open(&reg, items, &recipes, 1, store).unwrap();
        let mut world = World::new();
        world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
        world.drain_events();
        let chests = Containers::new(&reg, 64);
        Self {
            reg,
            world,
            state,
            chests,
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

    /// 控制器朝北的堆芯；`steam` 决定装不装蒸汽口和进水口。
    fn core(&mut self, steam: bool) {
        for x in -3i32..=3 {
            for y in -1..=2 {
                for z in 0..=6 {
                    let ring = x.abs() == 3 || z == 0 || z == 6;
                    let corner = x.abs() == 3 && (z == 0 || z == 6);
                    if y == -1 || (ring && y < 2) || corner {
                        self.put([x, y, z], "fission_core_casing_t3");
                    }
                }
            }
        }
        self.put([0, 0, 0], "fission_core_controller_t3");
        self.put([3, 0, 3], "port_energy_t3");
        self.put([-3, 0, 3], "port_energy_t3");
        if steam {
            self.put(WATER, "port_fluid_in_t1");
            self.put(STEAM, "fission_steam_port_t3");
        }
        self.flush();
        for (r, c) in [(1, 1), (1, 2), (2, 1), (2, 2)] {
            self.put([c - 2, 0, r + 1], "fission_fuel_rod");
        }
        for (r, c) in [
            (0, 1),
            (0, 2),
            (1, 0),
            (2, 0),
            (3, 1),
            (3, 2),
            (1, 3),
            (2, 3),
        ] {
            self.put([c - 2, 0, r + 1], "fission_heat_sink");
        }
        self.flush();
        assert_eq!(self.state.powerplants.count(), 1);
    }

    /// 汽轮机背对堆芯，进汽口隔一节管子正对蒸汽口；冷凝水从底下绕回进水口。
    fn turbine(&mut self) {
        for x in -3..=-1 {
            for y in -1..=1 {
                for z in 8..=13 {
                    if !(x == -2 && y == 0 && (9..=12).contains(&z)) {
                        self.put([x, y, z], "shell_t1");
                    }
                }
            }
        }
        self.put(TURBINE, "turbine_controller_t3");
        self.put(INLET, "turbine_steam_inlet_t3");
        self.put(OUTLET, "turbine_condensate_outlet_t3");
        self.put([-1, 0, 10], "port_energy_t3");
        self.put([-3, 0, 10], "port_energy_t3");
        self.put([-2, 0, 7], "fluid_pipe_t3");
        for d in RETURN {
            self.put(d, "fluid_pipe_t3");
        }
        self.flush();
        assert_eq!(self.state.powerplants.count(), 2);
        let rotor = self
            .state
            .industry
            .items()
            .id("turbine_rotor_iron")
            .unwrap()
            .0;
        let put = |m: &mut mw_machine::Machine| m.input.insert(rotor, 1);
        assert_eq!(self.state.industry.with_machine(at(TURBINE), put), Some(1));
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

    /// 一根燃料棒已烧掉的半毫秒数。
    fn rod_used(&self) -> u64 {
        14_400_000
            - self
                .state
                .powerplants
                .fission_life(at([0, 0, 0]), 1, 1)
                .unwrap()
    }

    fn buffered(&self) -> u64 {
        let grid = self.state.industry.shop.factory.plant.grid();
        (0..grid.spec().sources.len()).map(|i| grid.fuel(i)).sum()
    }
}

fn boiling(step: u64, ms: u64) -> (u32, u32, u64) {
    let mut s = Site::open(None);
    s.core(true);
    s.water(2_000);
    s.run(step, ms);
    (s.tank(WATER), s.tank(STEAM), s.buffered())
}

#[test]
fn spare_heat_boils_water_at_every_step() {
    for step in [10, 50, 250, 1_000] {
        assert_eq!(
            boiling(step, 10_000),
            (720, 1_280, 1_600_000),
            "步长 {step}"
        );
    }
}

#[test]
fn the_core_derates_once_the_water_is_gone() {
    let derated = |steam: bool, ms: u64| {
        let mut s = Site::open(None);
        s.core(steam);
        if steam {
            s.water(2_000);
        }
        s.run(50, ms);
        s.rod_used()
    };
    // 满功率每毫秒烧 2 个半毫秒，降功率烧 1 个。
    assert_eq!(derated(false, 75_000), 150_000);
    assert_eq!(derated(false, 85_000), 160_000);
    assert_eq!(derated(true, 85_000), 170_000);
    assert_eq!(derated(true, 100_000), 90_625 * 2 + 9_375);
}

#[test]
fn a_turbine_runs_on_core_steam_and_returns_the_water() {
    let run = |step: u64| {
        let mut s = Site::open(None);
        s.core(true);
        s.turbine();
        s.water(2_000);
        s.run(step, 60_000);
        let tanks: u32 = [WATER, STEAM, INLET, OUTLET]
            .map(|d| s.tank(d))
            .iter()
            .sum();
        (s.buffered(), tanks)
    };
    let (energy, _) = run(50);
    // 堆芯自己的缓冲已满（两口各 270 单位/秒 × 10 秒 = 5,400 单位），多出来的全是汽轮机发的。
    let turbine = energy - 5_400_000;
    // 铁叶轮每毫升汽 350 毫单位；造汽 7,680 毫升，管里和罐里最多压着几十毫升。
    let used = turbine / 350;
    assert!((7_640..=7_680).contains(&used), "用汽 {used}");
    for step in [10, 50, 250, 1_000] {
        let (e, tanks) = run(step);
        assert_eq!(e, energy, "步长 {step}");
        // 少掉的只有用汽量的一成，外加还在两段管里走的（不到 100 毫升）。
        let left = 2_000 - used / 10;
        let tanks = u64::from(tanks);
        assert!(
            tanks <= left && tanks + 100 >= left,
            "步长 {step}：{tanks} / {left}"
        );
    }
}
