//! 催化熔炉（单机与服务端共用 `FactoryState`）：结构成形后各口分别备料，做完合金与残液各走各的出口。
//!
//! 手算（暂定数值）：钨锭 4、钛锭 4、镍锭 2 加 1,000 毫升催化液，20 秒出催化合金锭 8、残液 900 毫升。
//! 放两批的锭、2,000 毫升催化液：两批共 16 锭、1,800 毫升残液。断电进度暂停，读档后接着走。

use mw_factory_host::FactoryState;
use mw_machine::{Machine, SiteKind, SiteSpec};
use mw_mod_endgame_site::{CatalystReading, CatalystWait};
use mw_mod_logistics::site::Containers;
use mw_power::SourceKind;
use mw_save::{ChunkStore, DirStore};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, WorldEvent, AIR};

const O: BlockPos = BlockPos::new(8, 4, 8);
const SOURCE: [i32; 3] = [2, -2, 0];
const CABLE: [i32; 3] = [1, -2, 0];
const ITEM_IN: [i32; 3] = [-1, 0, 0];
const ITEM_OUT: [i32; 3] = [1, 0, 0];
const FLUID_IN: [i32; 3] = [0, -1, 1];
const RESIDUE: [i32; 3] = [0, -1, -1];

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
        self.put([0, 0, 0], "catalyst_forge_controller");
        for d in [[1, 0, 1], [1, 0, -1], [-1, 0, 1], [-1, 0, -1], [0, 0, -1]] {
            self.put(d, "catalyst_forge_shell");
        }
        self.put([0, 1, 0], "catalyst_forge_coil_t6");
        self.put(ITEM_IN, "catalyst_forge_item_in");
        self.put(ITEM_OUT, "catalyst_forge_item_out");
        self.put(FLUID_IN, "catalyst_forge_catalyst_in");
        self.put(RESIDUE, "catalyst_forge_residue_out");
        self.put([0, -1, 0], "catalyst_forge_energy_port_t6");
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

    fn load(&mut self, batches: u32) {
        for &(key, n) in mw_mod_endgame_site::CATALYST_SMELTS[1].inputs {
            let id = self.item(key);
            self.with(ITEM_IN, |m| {
                assert_eq!(m.input.insert(id, n * batches), n * batches)
            });
        }
        let fluid = self
            .state
            .industry
            .shop
            .fluid_id("catalyst_fluid_t6")
            .unwrap();
        self.with(FLUID_IN, |m| {
            let mut t = m.tanks_in[0].write().unwrap();
            assert_eq!(t.fill(fluid, 1000 * batches).unwrap(), 1000 * batches);
        });
    }

    fn made(&mut self) -> u32 {
        let id = self.item("catalyst_alloy_ingot");
        self.with(ITEM_OUT, |m| m.output.count(id))
    }

    fn residue(&mut self) -> u32 {
        self.with(RESIDUE, |m| {
            m.tanks_out[0].read().unwrap().contents().map_or(0, |c| c.1)
        })
    }

    fn reading(&self) -> CatalystReading {
        self.state.catalyst_forges.reading(at([0, 0, 0])).unwrap()
    }

    fn run(&mut self, ms: u64) {
        for _ in 0..ms / 1000 {
            self.state.advance(1000).unwrap();
            self.now += 1000;
        }
    }
}

#[test]
fn a_formed_forge_runs_two_batches_from_its_separate_ports() {
    for single in [false, true] {
        let mut s = Site::open(None);
        s.build(single);
        s.run(2000);
        assert_eq!(s.reading().wait, Some(CatalystWait::Items));
        s.load(2);
        s.run(60_000);
        assert_eq!(s.made(), 16, "single={single}");
        assert_eq!(s.residue(), 1800);
        assert_eq!(s.reading().batches, 2);
        assert_eq!(s.reading().wait, Some(CatalystWait::Items));
    }
}

#[test]
fn a_batch_pauses_without_power_and_survives_save_and_load() {
    let dir = std::env::temp_dir().join(format!("mw-catalyst-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut s = Site::open(None);
    s.build(true);
    s.load(1);
    s.run(10_000);
    s.power(0);
    s.run(60_000);
    assert_eq!(s.made(), 0);
    assert!(s.reading().running);
    let mut store = DirStore::create(&dir, &s.reg, Default::default()).unwrap();
    store.begin_batch();
    assert!(s.state.save_domains(&mut store).is_empty());
    store.flush().unwrap();
    let mut r = Site::open(Some(&mut store));
    r.world = s.world;
    r.now = s.now;
    r.single = true;
    r.state.align(s.now, &mut store).unwrap();
    r.source();
    r.feed_events(&[WorldEvent::ChunkLoaded(ChunkPos::new(0, 0, 0))]);
    r.power(2430);
    r.run(15_000);
    assert_eq!(r.made(), 8);
    assert_eq!(r.residue(), 900);
    let _ = std::fs::remove_dir_all(&dir);
}

/// 装了阵列的炉读得出汇聚度，没装的没有这一项。
#[test]
fn a_converge_array_shows_its_focus_and_it_climbs_with_work() {
    let mut s = Site::open(None);
    s.put([0, 2, 0], "catalyst_converge_array");
    s.build(true);
    assert_eq!(s.reading().focus, Some(0));
    s.load(2);
    s.run(45_000);
    assert_eq!(s.made(), 16);
    // 开工 40 秒 / 7,200 秒，不到 1%。
    assert_eq!(s.reading().focus, Some(0));
    let mut plain = Site::open(None);
    plain.build(true);
    assert_eq!(plain.reading().focus, None);
}

/// 手算：原初合金一批吃星熔合金锭 4、六种致密核各 1、七档催化液 1,000 毫升，出 1 锭、残液 900 毫升。
/// 六档线圈不开；换七档后开工。
#[test]
fn primal_alloy_needs_the_tier_seven_coil() {
    let mut s = Site::open(None);
    s.build(true);
    for &(key, n) in mw_mod_endgame_site::CATALYST_SMELTS[0].inputs {
        let id = s.item(key);
        s.with(ITEM_IN, |m| assert_eq!(m.input.insert(id, n), n, "{key}"));
    }
    let fluid = s.state.industry.shop.fluid_id("catalyst_fluid_t7").unwrap();
    s.with(FLUID_IN, |m| {
        let mut t = m.tanks_in[0].write().unwrap();
        assert_eq!(t.fill(fluid, 1000).unwrap(), 1000);
    });
    s.run(30_000);
    assert_eq!(s.reading().batches, 0);
    s.put([0, 1, 0], "catalyst_forge_coil_t7");
    s.flush();
    s.run(30_000);
    assert_eq!(s.reading().batches, 1);
    let ingot = s.item("primal_alloy_ingot");
    assert_eq!(s.with(ITEM_OUT, |m| m.output.count(ingot)), 1);
    assert_eq!(s.residue(), 900);
}

/// 页面按钮：点数不够时按不了；100 批加喂入 100 升得 2 点，才能点一个节点。
#[test]
fn milestone_nodes_need_points() {
    let mut s = Site::open(None);
    s.build(true);
    let pos = O;
    assert!(!s.state.press_endgame(pos, "catalyst_node_pick:fast"));
    let reading = s.reading();
    assert_eq!((reading.points(), reading.nodes.picked), (0, 0));
}
