//! 断电记录仪：停摆记一条、不重复记、与步长无关、存读档保留。
//!
//! 布局（y=1、z=1）：发电机 x=0，线缆 x=1..3，粉碎机 x=4，记录仪贴在 x=2 线缆上方。
//! 手算：推进到 2500 毫秒时粉碎机一直有电（整秒 1000、2000 采样，都在运转）；此刻拆掉 x=1 的线缆，
//! 第一个之后的整秒 3000 毫秒采样到粉碎机停摆，原因是没有供电，只记这一条。
//! 走到 8000 毫秒时它距现在 8000 - 3000 = 5000 毫秒，位置是粉碎机 (4,1,1)。

use mw_factory_host::{FactoryState, MachineWindow, OutageRow};
use mw_mod_logistics::site::Containers;
use mw_save::{ChunkStore, DirStore};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, WorldEvent, AIR};

const CRUSHER: BlockPos = BlockPos::new(4, 1, 1);
const RECORDER: BlockPos = BlockPos::new(2, 2, 1);
const CUT: BlockPos = BlockPos::new(1, 1, 1);

struct Site {
    reg: Registry,
    world: World,
    state: FactoryState,
    chests: Containers,
}

fn registry() -> Registry {
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
    mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
    for name in mw_mod_structure::KILN_BLOCKS {
        reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
    }
    reg
}

impl Site {
    fn open(store: Option<&mut DirStore>) -> (Self, u64) {
        let reg = registry();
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
        };
        (site, now)
    }

    fn set(&mut self, pos: BlockPos, name: &str) {
        let id = self.reg.lookup(&format!("base:{name}")).unwrap();
        self.world.set_block(pos, id);
    }

    fn flush(&mut self) {
        let events = self.world.drain_events();
        self.state.on_events(&self.world, &events, &mut self.chests);
    }

    fn build() -> Self {
        let (mut s, _) = Self::open(None);
        s.set(BlockPos::new(0, 1, 1), "generator");
        for x in 1..4 {
            s.set(BlockPos::new(x, 1, 1), "cable");
        }
        s.set(CRUSHER, "crusher");
        s.set(RECORDER, "outage_recorder");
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
            .with_machine(CRUSHER, |m| m.input.insert(ore, 40));
        assert_eq!(put, Some(40));
        s
    }

    fn cut(&mut self) {
        self.world.set_block(CUT, AIR);
        self.flush();
    }

    /// 按 `step` 毫秒一步走到 `until`。
    fn run(&mut self, until: u64, step: u64) {
        while self.state.industry.now_ms() < until {
            let left = until - self.state.industry.now_ms();
            self.state.advance(step.min(left)).unwrap();
        }
    }

    fn window(&self) -> MachineWindow {
        self.state.machine_window(RECORDER, 0).expect("记录仪窗口")
    }
}

fn expected(age_ms: u64) -> Vec<OutageRow> {
    vec![OutageRow {
        age_ms,
        pos: [4, 1, 1],
        blackout: true,
    }]
}

fn scenario(step: u64) -> Site {
    let mut s = Site::build();
    s.run(2_500, step);
    assert_eq!(s.window().outages, Some(vec![]), "有电时没有记录");
    s.cut();
    s.run(8_000, step);
    s
}

#[test]
fn one_blackout_is_recorded_once() {
    let s = scenario(8_000);
    assert_eq!(s.window().outages, Some(expected(5_000)));
}

#[test]
fn the_step_size_does_not_change_the_records() {
    for step in [1, 37, 1_000, 2_300] {
        let s = scenario(step);
        assert_eq!(s.window().outages, Some(expected(5_000)), "步长 {step}");
    }
    let mut s = Site::build();
    s.state.advance_scheduled(2_500, None, |_| {}).unwrap();
    s.cut();
    s.state.advance_scheduled(5_500, None, |_| {}).unwrap();
    assert_eq!(s.window().outages, Some(expected(5_000)));
}

#[test]
fn records_survive_a_save_and_load_without_repeating() {
    let mut s = scenario(100);
    let dir = std::env::temp_dir().join(format!("mw-outage-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut store = DirStore::create(&dir, &s.reg, Default::default()).unwrap();
    store.begin_batch();
    assert!(s.state.save_domains(&mut store).is_empty());
    store.flush().unwrap();
    let (mut r, now) = Site::open(Some(&mut store));
    r.world = s.world;
    r.state.align(now, &mut store).unwrap();
    assert_eq!(r.window().outages, Some(expected(5_000)), "区块加载前就在");
    let events = [WorldEvent::ChunkLoaded(ChunkPos::new(0, 0, 0))];
    r.state.on_events(&r.world, &events, &mut r.chests);
    r.run(20_000, 250);
    // 仍停着，不再记第二条；距现在 20000 - 3000 = 17000 毫秒。
    assert_eq!(r.window().outages, Some(expected(17_000)));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn removing_the_recorder_drops_its_records() {
    let mut s = scenario(500);
    s.world.set_block(RECORDER, AIR);
    s.flush();
    assert!(s.state.machine_window(RECORDER, 0).is_none());
    assert!(!s.state.is_outage_recorder(RECORDER));
}
