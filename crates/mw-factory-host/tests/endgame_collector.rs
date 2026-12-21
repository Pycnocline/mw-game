//! 微粒收集器（单机与服务端共用 `FactoryState`）：放下方块即入网，每个收集单元每秒 20 单位（占位值），
//! 满额拿到电才走进度，每 300 秒一份星际微粒，搬进该格机器的输出缓冲。
//!
//! 手算（期望值取自 `mw-endgame` 的收集器规则：每份 300,000 单元·毫秒，一格方块一个单元）：
//! - 供电充足时，450 秒走 450,000 单元·毫秒，产出 1 份，进度剩 150,000；
//! - 900 秒走 900,000，产出 3 份，进度归零；
//! - 断电时一毫秒也不走，进度保留；
//! - 输出缓冲 64 份，预先放满后，再走 300 秒产出的 1 份留在单元里（不申请电，不丢），
//!   取走 10 份后下一次推进把它搬进来，缓冲 64 - 10 + 1 = 55 份。

use mw_factory_host::FactoryState;
use mw_machine::{SiteKind, SiteSpec};
use mw_mod_logistics::site::Containers;
use mw_power::SourceKind;
use mw_save::{ChunkStore, DirStore};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, WorldEvent, AIR};

const O: BlockPos = BlockPos::new(2, 4, 8);
/// 电源端子、电缆、收集器沿 +x 排开。
const SOURCE: [i32; 3] = [0, 0, 0];
const CABLE: [i32; 3] = [1, 0, 0];
const COLLECTOR: [i32; 3] = [2, 0, 0];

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
        mw_content::shard_extra::register_extra_blocks(
            &mut reg,
            mw_content::shard_items::ENDGAME_GROUPS,
        )
        .unwrap();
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

    fn flush(&mut self, single_player: bool) {
        let events = self.world.drain_events();
        let back = if single_player {
            self.state
                .on_events_with_chests(&self.world, &events, &events, &mut self.chests)
        } else {
            self.state.on_events(&self.world, &events, &mut self.chests)
        };
        assert!(back.is_empty());
    }

    fn put(&mut self, d: [i32; 3], name: &str) {
        let id = self.reg.lookup(&format!("base:{name}")).unwrap();
        self.world.set_block(at(d), id);
    }

    /// 五档免费电源端子（输出 1000 单位/秒）、五档电缆、收集器。
    fn build(&mut self, single_player: bool) {
        let spec = SiteSpec {
            tier: 5,
            width: 1,
            priority: 0,
            kind: SiteKind::Source {
                kind: SourceKind::Free,
                max_output: 1000,
            },
        };
        let f = &mut self.state.industry.shop.factory;
        f.set_site_terminals_for("test", &[(at(SOURCE), spec)]);
        self.put(CABLE, "cable_t5");
        self.put(COLLECTOR, "particle_collector");
        self.flush(single_player);
        self.power(1000);
    }

    fn power(&mut self, units: u64) {
        let f = &mut self.state.industry.shop.factory;
        let i = f.power.site_source(at(SOURCE)).unwrap();
        f.plant.grid_mut().set_free_output(i, units);
    }

    fn run(&mut self, step_ms: u64, ms: u64) {
        for _ in 0..ms / step_ms {
            self.state.advance(step_ms).unwrap();
            self.now += step_ms;
        }
    }

    fn particle(&self) -> u32 {
        self.state
            .industry
            .items()
            .id("stellar_particle")
            .unwrap()
            .0
    }

    fn output(&self) -> u32 {
        let id = self.particle();
        let read = |m: &mw_machine::Machine| m.output.count(id);
        self.state
            .industry
            .read_machine(at(COLLECTOR), read)
            .unwrap()
    }

    fn progress(&self) -> u64 {
        self.state.endgame.reading(at(COLLECTOR)).unwrap().1
    }
}

#[test]
fn a_placed_collector_is_a_machine_and_a_load_on_the_grid() {
    let mut s = Site::open(None);
    s.build(false);
    assert_eq!(s.state.endgame.count(), 1);
    assert!(s.state.industry.is_machine(at(COLLECTOR)));
    s.run(1000, 450_000);
    assert_eq!((s.output(), s.progress()), (1, 150_000));
    s.run(1000, 450_000);
    assert_eq!((s.output(), s.progress()), (3, 0));
}

#[test]
fn the_single_player_entry_wires_the_same_collector() {
    let mut s = Site::open(None);
    s.build(true);
    assert_eq!(s.state.endgame.count(), 1);
    s.run(1000, 900_000);
    assert_eq!((s.output(), s.progress()), (3, 0));
}

#[test]
fn the_ledger_does_not_depend_on_the_step() {
    let ledger = |step| {
        let mut s = Site::open(None);
        s.build(false);
        s.run(step, 450_000);
        (s.output(), s.progress())
    };
    assert_eq!(ledger(1000), (1, 150_000));
    for step in [10, 250, 5_000, 450_000] {
        assert_eq!(ledger(step), (1, 150_000), "步长 {step} 毫秒");
    }
}

#[test]
fn no_power_means_no_progress_and_the_progress_is_kept() {
    let mut s = Site::open(None);
    s.build(false);
    s.run(1000, 100_000);
    assert_eq!(s.progress(), 100_000);
    s.power(0);
    s.run(1000, 500_000);
    assert_eq!((s.output(), s.progress()), (0, 100_000));
    s.power(1000);
    s.run(1000, 200_000);
    assert_eq!((s.output(), s.progress()), (1, 0));
}

#[test]
fn a_full_output_buffer_holds_the_particle_and_stops_asking_for_power() {
    let mut s = Site::open(None);
    s.build(false);
    let id = s.particle();
    let fill = |m: &mut mw_machine::Machine| m.output.insert(id, 64);
    assert_eq!(s.state.industry.with_machine(at(COLLECTOR), fill), Some(64));
    s.run(1000, 300_000);
    assert_eq!(s.output(), 64);
    assert_eq!(s.state.endgame.reading(at(COLLECTOR)), Some((1, 0)));
    let take = |m: &mut mw_machine::Machine| m.output.extract(id, 10);
    assert_eq!(s.state.industry.with_machine(at(COLLECTOR), take), Some(10));
    s.run(1000, 1000);
    assert_eq!(s.output(), 55);
    assert_eq!(s.state.endgame.reading(at(COLLECTOR)).unwrap().0, 0);
}

#[test]
fn breaking_the_block_retires_the_unit() {
    let mut s = Site::open(None);
    s.build(false);
    s.run(1000, 100_000);
    s.world.set_block(at(COLLECTOR), AIR);
    // 拆掉的机器退回自己的方块物品。
    let events = s.world.drain_events();
    let back = s.state.on_events(&s.world, &events, &mut s.chests);
    assert!(!back.is_empty());
    assert_eq!(s.state.endgame.count(), 0);
    assert_eq!(
        s.state
            .industry
            .shop
            .factory
            .power
            .site_store(at(COLLECTOR)),
        None
    );
    s.run(1000, 400_000);
    assert_eq!(s.state.endgame.reading(at(COLLECTOR)), None);
}

#[test]
fn the_collector_survives_a_save_and_load_and_keeps_producing() {
    let dir = std::env::temp_dir().join(format!("mw-collector-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut s = Site::open(None);
    s.build(false);
    // 存档时刻落在两次事件之间：250 秒时存，进度必须是 250,000 而不是上一次事件的值。
    s.run(1000, 250_000);
    let mut store = DirStore::create(&dir, &s.reg, Default::default()).unwrap();
    store.begin_batch();
    assert!(s.state.save_domains(&mut store).is_empty());
    store.flush().unwrap();
    let mut r = Site::open(Some(&mut store));
    r.world = s.world;
    r.now = s.now;
    r.state.align(s.now, &mut store).unwrap();
    // 读档后电源端子要自己重建，方块与电缆区块事件照常到来。
    let spec = SiteSpec {
        tier: 5,
        width: 1,
        priority: 0,
        kind: SiteKind::Source {
            kind: SourceKind::Free,
            max_output: 1000,
        },
    };
    let f = &mut r.state.industry.shop.factory;
    f.set_site_terminals_for("test", &[(at(SOURCE), spec)]);
    r.flush_load();
    assert_eq!(r.state.endgame.count(), 1);
    r.power(1000);
    // 再走 650 秒：共 900 秒，3 份。
    r.run(1000, 650_000);
    assert_eq!((r.output(), r.progress()), (3, 0));
    let _ = std::fs::remove_dir_all(&dir);
}

impl Site {
    fn flush_load(&mut self) {
        let events = [WorldEvent::ChunkLoaded(ChunkPos::new(0, 0, 0))];
        self.state.on_events(&self.world, &events, &mut self.chests);
    }
}
