//! 池式大堆芯与整机汽轮机组在工厂里运转（单机与服务端共用 `FactoryState`）。
//!
//! 手算：
//! - 控制棒每毫秒走一格，全程 100,000 格；满功率时一件组件每毫秒放 100,000 份热，1 毫升蒸汽要
//!   200,000 份。64 件从停堆升 10,000 毫秒，放热 64 × 10,000 × 10,001 ÷ 2 = 3,200,320,000 份，
//!   合 16,001 毫升蒸汽，用掉等量的水；四个 14,000 毫升的进水口剩 39,999 毫升。
//! - 只放 20 根燃料棒：每 9 根拼一件，装两件，剩 2 根留在口里。
//! - 机组四个进汽口各 8,000 毫升，共 32,000 毫升，正好满汽一秒：每毫升 450 毫单位，发 14,400,000
//!   毫单位；九成变回水，28,800 毫升。
//! - 单根七档流体管每秒 8,000 毫升，所以只接一根时机组稳定在 8,000 × 450 ÷ 1000 = 3,600 单位/秒。

use mw_factory_host::{structure_blueprints, FactoryState};
use mw_machine::Machine;
use mw_mod_logistics::site::Containers;
use mw_mod_structure::{preview, Blueprint, Facing};
use mw_world::{BlockAccess, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

const POOL_ID: &str = "base:pool_core";
const GRAND_TURBINE_ID: &str = "base:grand_turbine";
/// 大堆芯的控制器，朝北。池中心在它后面九格。
const POOL: BlockPos = BlockPos::new(0, 20, 0);
/// 机组的控制器，在大堆芯左边，进汽端正对蒸汽口，隔两格管道。
const GRAND: BlockPos = BlockPos::new(-65, 20, 8);
const STEAM: [[i32; 3]; 4] = [[-9, 0, 6], [-9, 0, 8], [-9, 0, 10], [-9, 0, 12]];
const WATER: [[i32; 3]; 4] = [[9, 0, 6], [9, 0, 8], [9, 0, 10], [9, 0, 12]];
const FRESH: [i32; 3] = [-2, 0, 18];
/// 进汽口、冷凝水出口与能量口，也都相对大堆芯的控制器。
const INLETS: [[i32; 3]; 4] = [[-12, 0, 6], [-12, 0, 10], [-12, -2, 8], [-12, 2, 8]];
const OUTLETS: [i32; 6] = [-47, -43, -37, -33, -27, -23];

struct Site {
    reg: Registry,
    world: World,
    state: FactoryState,
    chests: Containers,
}

fn at(d: [i32; 3]) -> BlockPos {
    POOL.offset(d)
}

impl Site {
    fn open() -> Self {
        let mut reg = Registry::new();
        mw_machine::register_machine_blocks(&mut reg).unwrap();
        mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
        mw_content::shard_blocks::register_glow_twins(&mut reg).unwrap();
        mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
        for name in mw_mod_structure::KILN_BLOCKS {
            reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
        }
        let (items, recipes) = mw_content::default_items().unwrap();
        let (state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
        let mut world = World::new();
        for cx in -5..=1 {
            for cy in 0..=1 {
                for cz in -1..=1 {
                    world.insert_chunk(ChunkPos::new(cx, cy, cz), Chunk::filled(AIR));
                }
            }
        }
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

    fn put(&mut self, pos: BlockPos, name: &str) {
        let id = self.reg.lookup(&format!("base:{name}")).unwrap();
        self.world.set_block(pos, id);
    }

    /// 照蓝图搭一座：口位全放外壳，再由调用方换上要的口。
    fn build(&mut self, id: &str, controller: &str, pos: BlockPos, facing: Facing) {
        let bp = structure_blueprints(&self.reg)
            .iter()
            .map(|json| Blueprint::from_json(json, &self.reg).unwrap())
            .find(|bp| bp.id == id)
            .unwrap();
        let shell = self.reg.lookup("base:shell_t1").unwrap();
        for c in preview(&bp, pos, facing, 0) {
            let block = match c.allowed.contains(&shell) {
                true => shell,
                false => c.allowed[0],
            };
            self.world.set_block(c.pos, block);
        }
        self.put(pos, controller);
    }

    fn pool(&mut self, steam: &[[i32; 3]]) {
        self.build(POOL_ID, "pool_core_controller_t6", POOL, Facing::North);
        for &d in steam {
            self.put(at(d), "fission_steam_port_t3");
        }
        for d in WATER {
            self.put(at(d), "port_fluid_in_t7");
        }
        self.put(at(FRESH), "port_item_in");
        self.put(at([2, 0, 18]), "port_item_out");
        self.flush();
    }

    fn grand(&mut self, inlets: &[[i32; 3]], outlets: &[i32]) {
        let id = GRAND_TURBINE_ID;
        self.build(id, "grand_turbine_controller_t6", GRAND, Facing::West);
        for &d in inlets {
            self.put(at(d), "turbine_steam_inlet_t3");
        }
        for &x in outlets {
            self.put(at([x, -4, 8]), "turbine_condensate_outlet_t3");
        }
        self.put(at([-59, 0, 5]), "port_energy_t6");
        self.put(at([-59, 0, 11]), "port_energy_t6");
        self.flush();
    }

    /// 让口机器接上、开好容量，不走时间。
    fn wake(&mut self, plants: usize) {
        assert_eq!(self.state.powerplants.count(), plants);
        self.state.advance(0).unwrap();
    }

    fn machine<R>(&mut self, d: [i32; 3], f: impl FnOnce(&mut Machine) -> R) -> R {
        self.state.industry.with_machine(at(d), f).unwrap()
    }

    fn fill(&mut self, d: [i32; 3], fluid: &str, ml: u32) {
        let id = self.state.industry.shop.fluid_id(fluid).unwrap();
        let put = self.machine(d, |m| m.tanks_in[0].write().unwrap().fill(id, ml));
        assert_eq!(put, Ok(ml));
    }

    fn rods(&mut self, n: u32) {
        let id = self.item("fission_rod_fresh");
        assert_eq!(self.machine(FRESH, |m| m.input.insert(id, n)), n);
    }

    fn item(&self, key: &str) -> u32 {
        self.state.industry.items().id(key).unwrap().0
    }

    fn tanks(&mut self, cells: &[[i32; 3]]) -> u32 {
        let read = |m: &mut Machine| -> u32 {
            m.tanks_in
                .iter()
                .chain(&m.tanks_out)
                .filter_map(|t| t.read().unwrap().contents())
                .map(|(_, n)| n)
                .sum()
        };
        cells.iter().map(|&d| self.machine(d, read)).sum()
    }

    fn run(&mut self, step_ms: u64, ms: u64) {
        for _ in 0..ms / step_ms {
            self.state.advance(step_ms).unwrap();
        }
    }

    fn buffered(&self) -> u64 {
        let grid = self.state.industry.shop.factory.plant.grid();
        (0..grid.spec().sources.len()).map(|i| grid.fuel(i)).sum()
    }
}

#[test]
fn a_full_pool_makes_the_same_steam_at_every_step() {
    for step in [10, 50, 250, 1_000] {
        let mut s = Site::open();
        s.pool(&STEAM);
        s.wake(1);
        s.rods(64 * 9);
        for d in WATER {
            s.fill(d, "water", 14_000);
        }
        s.run(step, 10_000);
        assert_eq!(
            (s.tanks(&STEAM), s.tanks(&WATER)),
            (16_001, 39_999),
            "步长 {step}"
        );
    }
}

#[test]
fn rods_go_in_nine_at_a_time_and_the_grid_lights_up() {
    let mut s = Site::open();
    s.pool(&STEAM);
    s.wake(1);
    s.run(100, 1_000);
    let grid = |s: &Site| s.world.block(at([3, -12, 9])).unwrap();
    let dress = |s: &mut Site| {
        for (pos, id) in s.state.take_block_edits(&s.world) {
            s.world.set_block(pos, id);
        }
        s.flush();
        assert_eq!(s.state.powerplants.count(), 1);
    };
    dress(&mut s);
    assert_eq!(Some(grid(&s)), s.reg.lookup("base:pool_core_grid_t6_ready"));
    s.rods(20);
    s.run(100, 1_000);
    let fresh = s.item("fission_rod_fresh");
    assert_eq!(s.machine(FRESH, |m| m.input.count(fresh)), 2);
    dress(&mut s);
    assert_eq!(Some(grid(&s)), s.reg.lookup("base:pool_core_grid_t6_lit"));
}

#[test]
fn one_second_of_full_steam_through_the_grand_turbine() {
    for step in [10, 50, 250, 1_000] {
        let mut s = Site::open();
        s.grand(&INLETS, &OUTLETS);
        s.wake(1);
        for d in INLETS {
            s.fill(d, "steam", 8_000);
        }
        s.run(step, 1_000);
        let water = OUTLETS.map(|x| [x, -4, 8]);
        assert_eq!(
            (s.buffered(), s.tanks(&INLETS), s.tanks(&water)),
            (14_400_000, 0, 28_800),
            "步长 {step}"
        );
    }
}

#[test]
fn the_pool_drives_the_grand_turbine_through_one_pipe() {
    let run = |step: u64| {
        let mut s = Site::open();
        // 蒸汽口、进汽口、冷凝水出口各只装一个，其余口位是外壳。
        s.pool(&STEAM[2..3]);
        s.grand(&INLETS[1..2], &OUTLETS[5..]);
        let pipe = "fluid_pipe_t7";
        for x in [-10, -11] {
            s.put(at([x, 0, 10]), pipe);
        }
        // 冷凝水从机组底下绕过水池背后，到右侧最后一个进水口。
        let mut back: Vec<[i32; 3]> = (8..=22).map(|z| [-23, -5, z]).collect();
        back.extend((-22..=10).map(|x| [x, -5, 22]));
        back.extend((-4..=0).map(|y| [10, y, 22]));
        back.extend((12..=21).rev().map(|z| [10, 0, z]));
        for &d in &back {
            s.put(at(d), pipe);
        }
        s.flush();
        for (from, to) in [([-10, 0, 10], [-11, 0, 10]), (back[0], back[1])] {
            assert!(s.state.conduits.set_arrow(&s.world, at(from), at(to)));
        }
        // 箭头改了要再走一次事件，线路才按新方向重建。
        s.flush();
        s.wake(2);
        s.rods(64 * 9);
        for d in WATER {
            s.fill(d, "water", 14_000);
        }
        // 升到每秒 8,000 毫升要 25 秒，之后管道一直是满的。
        s.run(step, 30_000);
        let before = s.buffered();
        s.run(step, 5_000);
        (s.buffered() - before, s.tanks(&WATER[3..]))
    };
    let (energy, water) = run(50);
    assert_eq!(energy, 3_600 * 1_000 * 5);
    assert!(water > 0, "冷凝水要回得来");
    for step in [10, 250, 1_000] {
        assert_eq!(run(step), (energy, water), "步长 {step}");
    }
}
