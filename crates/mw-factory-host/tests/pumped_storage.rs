//! 抽水蓄能接进宿主：成形、只吃免费余电抽水、缺电放水、结构失效与读档保留，单机与服务端两个入口。
//!
//! 手算：上水库 10×10 一层水，高出控制器 10 格，W=100、H=10，上限 100×10×9 = 9,000 单位。
//! 一台二级抽水机组吃 90 单位/秒免费电，存 72；10 秒耗 900 存 720；125 秒蓄满 9,000。
//! 一台二级水轮发电机组每秒从水库取 100、送出 90；蓄电用的电网储能收 90 单位/秒，
//! 5 秒收到 450、水库减 500，720 - 500 = 220。
//! 水库挖掉一半（W=50）后上限 4,500；水头不变。

use mw_factory_host::{FactoryState, MachineWindow};
use mw_machine::{SiteKind, SiteSpec};
use mw_mod_logistics::site::Containers;
use mw_power::{ChargeMode, SourceKind};
use mw_save::{ChunkStore, DirStore};
use mw_world::{BlockDef, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

const CTL: BlockPos = BlockPos::new(3, 2, 3);
const PUMP: BlockPos = BlockPos::new(4, 2, 3);
const TURBINE: BlockPos = BlockPos::new(2, 2, 3);
/// 试验用的电源与受电储能，紧挨着抽水、水轮机组。
const SUN: BlockPos = BlockPos::new(5, 2, 3);
const SINK: BlockPos = BlockPos::new(1, 2, 3);

struct Site {
    reg: Registry,
    world: World,
    state: FactoryState,
    chests: Containers,
    /// 走单机入口（带箱子、分阶段推进），否则走服务端入口。
    single: bool,
}

impl Site {
    fn open(single: bool, store: Option<&mut DirStore>) -> Self {
        let mut reg = Registry::new();
        mw_machine::register_machine_blocks(&mut reg).unwrap();
        mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
        mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
        for name in mw_mod_structure::KILN_BLOCKS {
            reg.register(BlockDef::solid(name, 0)).unwrap();
        }
        reg.register(BlockDef::solid("base:water", 0)).unwrap();
        let (items, recipes) = mw_content::default_items().unwrap();
        let (state, _) = FactoryState::open(&reg, items, &recipes, 1, store).unwrap();
        let mut world = World::new();
        for y in 0..2 {
            world.insert_chunk(ChunkPos::new(0, y, 0), Chunk::filled(AIR));
        }
        world.drain_events();
        let chests = Containers::new(&reg, 64);
        Self {
            reg,
            world,
            state,
            chests,
            single,
        }
    }

    fn put(&mut self, p: BlockPos, name: &str) {
        let id = self.reg.lookup(&format!("base:{name}")).unwrap();
        self.world.set_block(p, id);
    }

    fn flush(&mut self) {
        let events = self.world.drain_events();
        let dropped = if self.single {
            self.state
                .on_events_with_chests(&self.world, &events, &events, &mut self.chests)
        } else {
            self.state.on_events(&self.world, &events, &mut self.chests)
        };
        assert!(dropped.is_empty());
    }

    fn run(&mut self, ms: u64, step: u64) {
        for _ in 0..ms / step {
            if self.single {
                self.state.advance_scheduled(step, None, |_| {}).unwrap();
            } else {
                self.state.advance(step).unwrap();
            }
        }
    }

    /// 上水库：y = CTL.y + 10 处的一层水里 `zs` 这几排（x 为 `1..11`）。
    fn water(&mut self, zs: std::ops::Range<i32>, name: Option<&str>) {
        for x in 1..11 {
            for z in zs.clone() {
                let p = BlockPos::new(x, CTL.y + 10, z);
                match name {
                    Some(n) => self.put(p, n),
                    None => {
                        self.world.set_block(p, AIR);
                    }
                }
            }
        }
    }

    fn build(&mut self) {
        self.water(1..11, Some("water"));
        // 机组、电源与受电储能下面一排线缆。
        for x in 1..=5 {
            self.put(BlockPos::new(x, CTL.y - 1, CTL.z), "cable_t2");
        }
        self.put(CTL, "pumped_station_controller_t2");
        self.put(PUMP, "pump_unit_t2");
        self.put(TURBINE, "turbine_unit_t2");
        self.flush();
    }

    /// 装上 90 单位/秒的免费电源（`on`），或换成收放电的储能。
    fn wire(&mut self, on: bool) {
        let factory = &mut self.state.industry.shop.factory;
        let spec = |kind| SiteSpec {
            tier: 2,
            width: 1,
            priority: 1,
            kind,
        };
        let sun = spec(SiteKind::Source {
            kind: SourceKind::Free,
            max_output: 90,
        });
        let sink = spec(SiteKind::Store {
            capacity: 100_000_000,
            leak: 0,
            charge: ChargeMode::Any,
        });
        let want = if on { (SUN, sun) } else { (SINK, sink) };
        factory.set_site_terminals_for("test", &[want]);
        if on {
            let i = factory.power.site_source(SUN).unwrap();
            factory.plant.grid_mut().set_free_output(i, 90);
        }
    }

    fn sunk(&self) -> u64 {
        let f = &self.state.industry.shop.factory;
        let i = f.power.site_store(SINK).unwrap();
        f.plant.grid().stored(i)
    }

    fn stored(&self) -> (u64, u64, u32) {
        let p = self.state.pumped_at(CTL).unwrap();
        (p.stored_units, p.max_units, p.head)
    }
}

fn charge_then_discharge(single: bool, step: u64) {
    let mut s = Site::open(single, None);
    s.build();
    assert_eq!(s.stored(), (0, 9_000, 10));
    s.wire(true);
    s.run(10_000, step);
    assert_eq!(s.stored(), (720, 9_000, 10));
    s.wire(false);
    s.run(5_000, step);
    assert_eq!(s.sunk(), 450_000);
    assert_eq!(s.stored(), (220, 9_000, 10));
}

#[test]
fn server_entry_charges_and_discharges() {
    charge_then_discharge(false, 50);
    charge_then_discharge(false, 5_000);
}

#[test]
fn single_player_entry_charges_and_discharges() {
    charge_then_discharge(true, 50);
    charge_then_discharge(true, 1_000);
}

#[test]
fn a_full_reservoir_stops_drawing_and_the_window_shows_it() {
    let mut s = Site::open(false, None);
    s.build();
    s.wire(true);
    s.run(200_000, 1_000);
    assert_eq!(s.stored(), (9_000, 9_000, 10));
    let w = s.state.machine_window(CTL, 1).unwrap();
    let back = MachineWindow::decode(&w.encode()).unwrap().pumped.unwrap();
    assert_eq!((back.water, back.head, back.stored_units), (100, 10, 9_000));
    assert_eq!(back.round_trip_permille, 720);
    assert!(s.state.machine_window(PUMP, 1).unwrap().pumped.is_some());
}

#[test]
fn breaking_and_shrinking_keep_the_water_within_the_new_capacity() {
    let mut s = Site::open(true, None);
    s.build();
    s.wire(true);
    s.run(10_000, 500);
    // 拆掉两个机组：暂停，存量保留。
    s.world.set_block(PUMP, AIR);
    s.world.set_block(TURBINE, AIR);
    s.flush();
    s.run(10_000, 500);
    let p = s.state.pumped_at(CTL).unwrap();
    assert!(!p.formed);
    assert_eq!(p.stored_units, 720);
    s.put(PUMP, "pump_unit_t2");
    s.put(TURBINE, "turbine_unit_t2");
    s.flush();
    assert_eq!(s.stored(), (720, 9_000, 10));
    s.water(6..11, None);
    s.flush();
    assert_eq!(s.stored(), (720, 4_500, 10));
}

#[test]
fn the_water_survives_a_save_and_load_in_both_entries() {
    for single in [false, true] {
        let dir = std::env::temp_dir().join(format!("mw-pumped-{}-{single}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut s = Site::open(single, None);
        s.build();
        s.wire(true);
        s.run(10_000, 500);
        let now = s.state.industry.now_ms();
        let mut store = DirStore::create(&dir, &s.reg, Default::default()).unwrap();
        store.begin_batch();
        assert!(s.state.save_domains(&mut store).is_empty());
        store.flush().unwrap();
        let mut r = Site::open(single, Some(&mut store));
        r.world = s.world;
        r.state.align(now, &mut store).unwrap();
        for y in 0..2 {
            let at = ChunkPos::new(0, y, 0);
            if let Some(chunk) = r.world.remove_chunk(at) {
                r.world.insert_chunk(at, chunk);
            }
        }
        r.flush();
        assert_eq!(r.stored(), (720, 9_000, 10));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
