//! 天体解析炉（单机与服务端共用 `FactoryState`）：结构成形后备齐样本、工质与出口空位即开工。
//!
//! 手算（期望值取自设计篇 `singularity-reactor.md` 的验收样例，样本表轻金属粉 600、硅砂 300、痕量 15）：
//! - 三级炉，一级压缩环、无时滞与稳定环：每批 1 份样本、600 秒、产出率 70%、每秒 1,000×2 = 2,000 单位，
//!   每批耗能 1,200,000；
//! - 第 1 批 420、210、10（10.5 余 500 千分之一），第 2 批痕量 11，两批共 21；
//! - 每批扣工质 100,000 毫升，返还高温工质 80,000 毫升；出口罐 80,000 满了下一批不开工；
//! - 断电进度暂停；第 80 秒断、第 300 秒复电，完工时刻整体后移 220 秒（820 秒）。

use mw_factory_host::FactoryState;
use mw_machine::{Machine, SiteKind, SiteSpec};
use mw_mod_logistics::site::Containers;
use mw_power::SourceKind;
use mw_save::{ChunkStore, DirStore};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, WorldEvent, AIR};

const O: BlockPos = BlockPos::new(8, 4, 8);
const SOURCE: [i32; 3] = [2, -2, 0];
const CABLE: [i32; 3] = [1, -2, 0];
const ENERGY: [i32; 3] = [0, -1, 0];
const SAMPLE: [i32; 3] = [-1, 0, 0];
const OUTPUT: [i32; 3] = [1, 0, 0];
const GAS: [i32; 3] = [0, -1, 1];
const HOT: [i32; 3] = [0, -1, -1];

fn at(d: [i32; 3]) -> BlockPos {
    O.offset(d)
}

struct Site {
    reg: Registry,
    world: World,
    state: FactoryState,
    chests: Containers,
    now: u64,
    single: bool,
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
            single: false,
        }
    }

    fn flush(&mut self) {
        let events = self.world.drain_events();
        self.feed_events(&events);
    }

    fn feed_events(&mut self, events: &[WorldEvent]) {
        if self.single {
            self.state
                .on_events_with_chests(&self.world, events, events, &mut self.chests);
        } else {
            self.state.on_events(&self.world, events, &mut self.chests);
        }
    }

    fn put(&mut self, d: [i32; 3], name: &str) {
        let id = self.reg.lookup(&format!("base:{name}")).unwrap();
        self.world.set_block(at(d), id);
    }

    fn source(&mut self) {
        let spec = SiteSpec {
            tier: 5,
            width: 1,
            priority: 0,
            kind: SiteKind::Source {
                kind: SourceKind::Free,
                max_output: 2430,
            },
        };
        let f = &mut self.state.industry.shop.factory;
        f.set_site_terminals_for("test", &[(at(SOURCE), spec)]);
    }

    fn power(&mut self, units: u64) {
        let f = &mut self.state.industry.shop.factory;
        let i = f.power.site_source(at(SOURCE)).unwrap();
        f.plant.grid_mut().set_free_output(i, units);
    }

    fn build(&mut self, single: bool) {
        self.single = single;
        self.source();
        self.put([0, 0, 0], "resolver_controller_t3");
        for d in [[1, 0, 1], [1, 0, -1], [-1, 0, 1], [-1, 0, -1], [0, 1, 0]] {
            self.put(d, "resolver_shell_t3");
        }
        self.put([0, 0, 1], "resolver_compress_ring_t1");
        self.put(SAMPLE, "resolver_sample_port");
        self.put(OUTPUT, "resolver_output_port");
        self.put(GAS, "resolver_medium_in");
        self.put(HOT, "resolver_medium_out");
        self.put(ENERGY, "resolver_energy_port_t5");
        self.put([0, -2, 0], "cable_t5");
        self.put(CABLE, "cable_t5");
        self.flush();
        self.power(2430);
    }

    fn item(&self, key: &str) -> u32 {
        self.state.industry.items().id(key).unwrap().0
    }

    fn with<R>(&mut self, d: [i32; 3], f: impl FnOnce(&mut Machine) -> R) -> R {
        self.state.industry.with_machine(at(d), f).unwrap()
    }

    fn samples(&mut self, level: u8, n: u32) {
        let id = self.item(&format!("region_sample_t{level}"));
        self.with(SAMPLE, |m| assert_eq!(m.input.insert(id, n), n));
    }

    fn gas(&mut self, ml: u32) {
        let id = self
            .state
            .industry
            .shop
            .fluid_id("resolver_medium_gas")
            .unwrap();
        self.with(GAS, |m| {
            let mut t = m.tanks_in[0].write().unwrap();
            assert_eq!(t.fill(id, ml).unwrap(), ml);
        });
    }

    fn hot(&mut self) -> u32 {
        self.with(HOT, |m| {
            let t = m.tanks_out[0].read().unwrap();
            t.contents().map_or(0, |c| c.1)
        })
    }

    fn drain_hot(&mut self) {
        self.with(HOT, |m| {
            m.tanks_out[0].write().unwrap().drain(80_000);
        });
    }

    fn outputs(&mut self) -> [u32; 3] {
        let ids = ["powder_aluminum", "powder_quartz", "powder_platinum"].map(|k| self.item(k));
        self.with(OUTPUT, |m| ids.map(|i| m.output.count(i)))
    }

    fn reading(&self) -> mw_mod_endgame_site::ResolverReading {
        self.state
            .resolvers
            .reading(&self.state.industry.shop.factory, at([0, 0, 0]))
            .unwrap()
    }

    fn run(&mut self, ms: u64) {
        for _ in 0..ms / 1000 {
            self.state.advance(1000).unwrap();
            self.now += 1000;
        }
    }
}

#[test]
fn a_formed_resolver_runs_two_batches_and_waits_for_the_hot_outlet() {
    for single in [false, true] {
        let mut s = Site::open(None);
        s.build(single);
        s.samples(1, 3);
        s.gas(100_000);
        s.run(599_000);
        assert_eq!(s.outputs(), [0, 0, 0]);
        assert!(s.reading().running);
        // 站点页读的就是这份读数。
        assert_eq!(
            s.state.endgame_view(at([0, 0, 0])),
            Some(mw_mod_endgame_site::EndgameView::Resolver(s.reading()))
        );
        s.run(2000);
        assert_eq!(s.outputs(), [420, 210, 10], "单机 {single}");
        assert_eq!(s.hot(), 80_000);
        assert_eq!(s.reading().spent_units, 1_200_000);
        // 出口罐没腾出来，下一批不开工，样本与工质不扣。
        s.gas(100_000);
        s.run(1000);
        assert_eq!(
            s.reading().blocked,
            Some(mw_mod_endgame_site::Blocked::OutputSpace { missing_ml: 80_000 })
        );
        s.drain_hot();
        s.run(601_000);
        assert_eq!(s.outputs(), [840, 420, 21]);
        assert_eq!(s.reading().batches, 2);
        let id = s.item("region_sample_t1");
        assert_eq!(s.with(SAMPLE, |m| m.input.count(id)), 3, "样本不消耗");
    }
}

#[test]
fn power_loss_pauses_and_a_higher_level_sample_is_refused() {
    let mut s = Site::open(None);
    s.build(false);
    s.samples(4, 1);
    s.gas(100_000);
    s.run(2000);
    assert_eq!(
        s.reading().blocked,
        Some(mw_mod_endgame_site::Blocked::LevelTooLow { need: 4, have: 3 })
    );
    s.samples(3, 1);
    s.run(80_000);
    s.power(0);
    s.run(220_000);
    s.power(2430);
    s.run(518_000);
    assert_eq!(s.outputs(), [0, 0, 0]);
    s.run(4000);
    assert_eq!(s.outputs(), [420, 210, 10]);
}

#[test]
fn a_batch_survives_save_and_load_with_its_remainder() {
    let dir = std::env::temp_dir().join(format!("mw-resolver-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut s = Site::open(None);
    s.build(false);
    s.samples(1, 2);
    s.gas(100_000);
    s.run(250_000);
    let mut store = DirStore::create(&dir, &s.reg, Default::default()).unwrap();
    store.begin_batch();
    assert!(s.state.save_domains(&mut store).is_empty());
    store.flush().unwrap();
    let mut r = Site::open(Some(&mut store));
    r.world = s.world;
    r.now = s.now;
    r.state.align(s.now, &mut store).unwrap();
    r.source();
    r.feed_events(&[WorldEvent::ChunkLoaded(ChunkPos::new(0, 0, 0))]);
    r.power(2430);
    r.run(349_000);
    assert_eq!(r.outputs(), [0, 0, 0]);
    r.run(2000);
    assert_eq!(r.outputs(), [420, 210, 10]);
    r.drain_hot();
    r.gas(100_000);
    r.run(602_000);
    assert_eq!(r.outputs(), [840, 420, 21]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// 炉所在的区块流出、别的区块又流入：不暂停也不停放，到点照样出货，回来后不重复。
#[test]
fn a_batch_finishes_on_time_while_its_chunk_is_away() {
    for single in [false, true] {
        let mut s = Site::open(None);
        s.build(single);
        s.samples(1, 1);
        s.gas(100_000);
        s.run(300_000);
        let chunk = s.world.remove_chunk(ChunkPos::new(0, 0, 0)).unwrap();
        s.flush();
        s.world
            .insert_chunk(ChunkPos::new(5, 0, 0), Chunk::filled(AIR));
        s.flush();
        assert!(s.reading().running);
        s.run(301_000);
        s.world.insert_chunk(ChunkPos::new(0, 0, 0), chunk);
        s.flush();
        assert_eq!(s.outputs(), [420, 210, 10], "单机 {single}");
        assert_eq!((s.hot(), s.reading().batches), (80_000, 1));
    }
}
