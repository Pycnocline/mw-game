//! 计量表时段累计：按游戏秒记电量、与步长无关、两个驱动入口一致、读档不清零、拆掉清零。
//!
//! 布局（y=1、z=1）：发电机 x=0，线缆 x=1、x=3，计量表 x=2，粉碎机 x=4。
//! 手算：配方表里粉碎铁矿是 2 件矿、5000 毫秒、耗能 100，即 20 单位/秒。
//! 放 20 件矿做 10 批，从 0 起连续做到 50000 毫秒，之后不再用电。
//! 所以第 1～50 个游戏秒各过 20 单位，之后为 0。
//! 推进到 30000 毫秒：最近 10 秒 10×20=200；1 分钟、10 分钟、1 小时都只有 30 秒 → 600。
//! 推进到 75000 毫秒：最近 10 秒 0；最近 1 分钟是第 16～75 秒，其中第 16～50 秒共 35 秒
//! → 700；10 分钟与 1 小时是全部 50 秒 → 1000。

use mw_factory_host::{FactoryState, GridHealth, MeterReadout};
use mw_mod_logistics::site::Containers;
use mw_save::{ChunkStore, DirStore};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, WorldEvent, AIR};

const METER: BlockPos = BlockPos::new(2, 1, 1);
const CRUSHER: BlockPos = BlockPos::new(4, 1, 1);
const BUSY: GridHealth = GridHealth {
    demand: 20,
    short: 0,
    shed: None,
};
const QUIET: GridHealth = GridHealth {
    demand: 0,
    short: 0,
    shed: None,
};
const AT_30S: MeterReadout = MeterReadout {
    power: 20,
    totals: [200, 600, 600, 600],
    health: BUSY,
};
const AT_75S: MeterReadout = MeterReadout {
    power: 0,
    totals: [0, 700, 1000, 1000],
    health: QUIET,
};

struct Site {
    reg: Registry,
    world: World,
    state: FactoryState,
    chests: Containers,
    /// 用带箱子与调度的单机入口。
    scheduled: bool,
}

impl Site {
    fn open(store: Option<&mut DirStore>, scheduled: bool) -> (Self, u64) {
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
        let site = Self {
            reg,
            world,
            state,
            chests,
            scheduled,
        };
        (site, now)
    }

    fn set(&mut self, pos: BlockPos, name: &str) {
        let id = self.reg.lookup(&format!("base:{name}")).unwrap();
        self.world.set_block(pos, id);
    }

    fn feed(&mut self, events: &[WorldEvent]) {
        if self.scheduled {
            self.state
                .on_events_with_chests(&self.world, events, events, &mut self.chests);
        } else {
            self.state.on_events(&self.world, events, &mut self.chests);
        }
    }

    fn flush(&mut self) {
        let events = self.world.drain_events();
        self.feed(&events);
    }

    fn build(scheduled: bool) -> Self {
        let (mut s, _) = Self::open(None, scheduled);
        s.set(BlockPos::new(0, 1, 1), "generator");
        s.set(BlockPos::new(1, 1, 1), "cable");
        s.set(METER, "grid_meter");
        s.set(BlockPos::new(3, 1, 1), "cable");
        s.set(CRUSHER, "crusher");
        s.flush();
        let coal = s
            .state
            .industry
            .add_fuel(BlockPos::new(0, 1, 1), "coal", 20);
        assert!(coal > 0);
        let ore = s.state.industry.items().id("iron_ore").unwrap().0;
        let put = s
            .state
            .industry
            .with_machine(CRUSHER, |m| m.input.insert(ore, 20));
        assert_eq!(put, Some(20));
        s
    }

    /// 按 `step` 毫秒一步走到 `until`。
    fn run(&mut self, until: u64, step: u64) {
        while self.state.industry.now_ms() < until {
            let dt = step.min(until - self.state.industry.now_ms());
            if self.scheduled {
                self.state.advance_scheduled(dt, None, |_| {}).unwrap();
            } else {
                self.state.advance(dt).unwrap();
            }
        }
    }

    fn reading(&self) -> MeterReadout {
        let window = self.state.machine_window(METER, 0).expect("计量表窗口");
        window.meter.expect("计量表读数")
    }
}

#[test]
fn totals_follow_game_seconds_whatever_the_step_and_entry() {
    for scheduled in [false, true] {
        for step in [37, 999, 1_000, 2_300, 30_000] {
            let mut s = Site::build(scheduled);
            s.run(30_000, step);
            assert_eq!(s.reading(), AT_30S, "步长 {step} {scheduled}");
            s.run(75_000, step);
            assert_eq!(s.reading(), AT_75S, "步长 {step} {scheduled}");
        }
    }
}

#[test]
fn totals_survive_a_save_and_load() {
    let mut s = Site::build(false);
    s.run(30_000, 50);
    let dir = std::env::temp_dir().join(format!("mw-meter-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut store = DirStore::create(&dir, &s.reg, Default::default()).unwrap();
    store.begin_batch();
    assert!(s.state.save_domains(&mut store).is_empty());
    store.flush().unwrap();
    let (mut r, now) = Site::open(Some(&mut store), true);
    r.world = s.world;
    r.state.align(now, &mut store).unwrap();
    r.feed(&[WorldEvent::ChunkLoaded(ChunkPos::new(0, 0, 0))]);
    r.run(75_000, 250);
    assert_eq!(r.reading(), AT_75S);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_replaced_meter_starts_from_zero() {
    let mut s = Site::build(false);
    s.run(30_000, 500);
    s.world.set_block(METER, AIR);
    s.flush();
    assert!(s.state.machine_window(METER, 0).is_none());
    s.set(METER, "grid_meter");
    s.flush();
    assert_eq!(s.reading().totals, [0; 4]);
}
