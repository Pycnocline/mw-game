//! 批量钻机（单机与服务端共用 `FactoryState`）：放在矿根正上方、接上电，按成分整批出矿。
//!
//! 期望值手算：一型每秒 1000 件；默认矿床表第 0 种矿根是铁 7、伴生铜 2、痕量锌 1，
//! 所以 10 秒出 10000 件，分别 7000、2000、1000。用电每秒 200 单位。

use mw_factory_host::{FactoryState, Motion};
use mw_machine::{SiteKind, SiteSpec};
use mw_mod_logistics::site::Containers;
use mw_power::SourceKind;
use mw_save::{ChunkStore, DirStore};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, WorldEvent, AIR};

const SOURCE: BlockPos = BlockPos::new(2, 4, 8);
const CABLE: BlockPos = BlockPos::new(3, 4, 8);
const DRILL: BlockPos = BlockPos::new(4, 4, 8);
const ROOT: BlockPos = BlockPos::new(4, 3, 8);

struct Site {
    reg: Registry,
    world: World,
    state: FactoryState,
    chests: Containers,
}

impl Site {
    fn open(store: Option<&mut DirStore>) -> Self {
        let mut reg = Registry::new();
        mw_worldgen::palette::Palette::register(&mut reg).unwrap();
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
        let (items, recipes) = items();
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

    fn put(&mut self, pos: BlockPos, name: &str) {
        let id = self.reg.lookup(&format!("base:{name}")).unwrap();
        self.world.set_block(pos, id);
    }

    fn flush(&mut self) {
        let events = self.world.drain_events();
        self.state.on_events(&self.world, &events, &mut self.chests);
    }

    fn source(&mut self) {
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
        f.set_site_terminals_for("test", &[(SOURCE, spec)]);
    }

    fn power(&mut self, units: u64) {
        let f = &mut self.state.industry.shop.factory;
        let i = f.power.site_source(SOURCE).unwrap();
        f.plant.grid_mut().set_free_output(i, units);
    }

    /// 矿根、电缆、钻机。
    fn build(root: Option<&str>) -> Self {
        let mut s = Self::open(None);
        s.source();
        if let Some(root) = root {
            s.put(ROOT, root);
        }
        s.put(CABLE, "cable_t5");
        s.put(DRILL, "bulk_drill_t1");
        s.flush();
        s.power(1000);
        s
    }

    fn run(&mut self, step_ms: u64, ms: u64) {
        for _ in 0..ms / step_ms {
            self.state.advance(step_ms).unwrap();
        }
    }

    fn output(&self, key: &str) -> u32 {
        let id = self.state.industry.items().id(key).unwrap().0;
        let read = |m: &mw_machine::Machine| m.output.count(id);
        self.state.industry.read_machine(DRILL, read).unwrap()
    }

    fn ores(&self) -> [u32; 3] {
        ["iron_ore", "copper_ore", "zinc_ore"].map(|k| self.output(k))
    }
}

fn items() -> (mw_items::ItemRegistry, mw_items::RecipeRegistry) {
    mw_content::default_items().unwrap()
}

#[test]
fn a_drill_on_a_vein_root_yields_its_composition() {
    let mut s = Site::build(Some("ore_root_0"));
    s.run(1000, 10_000);
    assert_eq!(s.ores(), [7000, 2000, 1000]);
}

#[test]
fn a_drill_facing_any_way_works_and_shows_it() {
    for turn in 0..4 {
        let mut s = Site::build(Some("ore_root_0"));
        let north = s.reg.lookup("base:bulk_drill_t1").unwrap();
        s.world.set_block(DRILL, mw_world::BlockId(north.0 + turn));
        s.flush();
        s.power(1000);
        s.run(1000, 10_000);
        assert_eq!(s.ores(), [7000, 2000, 1000], "朝向 {turn}");
        assert_eq!(s.state.motion(DRILL), Motion::Run);
        s.power(0);
        s.run(1000, 2_000);
        assert_eq!(s.state.motion(DRILL), Motion::Idle, "断电就停");
    }
}

#[test]
fn a_drill_without_a_root_or_without_power_yields_nothing() {
    let mut s = Site::build(None);
    s.run(1000, 10_000);
    assert_eq!(s.state.drills.held(DRILL), None);
    let mut s = Site::build(Some("ore_root_0"));
    s.power(0);
    s.run(1000, 10_000);
    assert_eq!(s.ores(), [0, 0, 0]);
}

#[test]
fn progress_survives_a_save_and_load() {
    let dir = std::env::temp_dir().join(format!("mw-drill-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut s = Site::build(Some("ore_root_0"));
    s.run(1000, 4_000);
    let mut store = DirStore::create(&dir, &s.reg, Default::default()).unwrap();
    store.begin_batch();
    assert!(s.state.save_domains(&mut store).is_empty());
    store.flush().unwrap();
    let mut r = Site::open(Some(&mut store));
    r.world = s.world;
    r.state.align(4_000, &mut store).unwrap();
    r.source();
    let events = [WorldEvent::ChunkLoaded(ChunkPos::new(0, 0, 0))];
    r.state.on_events(&r.world, &events, &mut r.chests);
    r.power(1000);
    r.run(1000, 6_000);
    assert_eq!(r.ores(), [7000, 2000, 1000]);
    let _ = std::fs::remove_dir_all(&dir);
}
