//! 分层储能塔（单机与服务端共用 `FactoryState`）：核心成形后第一个能量口登记成电网储能，
//! 容量按层数，存量按核心位置保留并存档。蓝图布局暂定，见 `mw_structure::vault_blueprint`。
//!
//! 手算（期望值取自设计篇 `energy-vault.md` 与规则库容量公式 1,000,000,000 × 4^(n−1)）：
//! - 一层容量 1,000,000,000，两层 4,000,000,000，三层 16,000,000,000；
//! - 免费电源每秒 1000 单位，满足负载为零时全部充入：100 秒充入 100,000 单位，再 50 秒共 150,000；
//! - 加层时存量不变（100,000 仍是 100,000），容量立即提高；
//! - 三层塔存量 5,000,000,000，拆掉第三层后容量 4,000,000,000，要先放出 5,000,000,000 − 4,000,000,000
//!   = 1,000,000,000 单位（设计篇“加层与拆层”样例），期间停止输入输出，存量不丢，放回层后恢复；
//! - 缺一个稳定器（核心东侧）时停止输入输出，缺失坐标就是核心 +x 一格，存量保持；放回后继续充电。

use mw_factory_host::FactoryState;
use mw_machine::{SiteKind, SiteSpec};
use mw_mod_endgame_site::{TowerStatus, VaultSite};
use mw_mod_logistics::site::Containers;
use mw_power::SourceKind;
use mw_save::{ChunkStore, DirStore};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, WorldEvent, AIR};

/// 核心位置；层向上占到 y+8，口在 y−1，都在同一个区块里。
const CORE: BlockPos = BlockPos::new(8, 4, 8);
/// 能量口在核心正下方；电缆与免费电源端子接在口下面（口周围十字的四格是可选口位，不放电缆）。
const PORT: [i32; 3] = [0, -1, 0];
const CABLE: [i32; 3] = [0, -2, 0];
const SOURCE: [i32; 3] = [0, -3, 0];
const STABILIZERS: [[i32; 3]; 4] = [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]];

fn at(d: [i32; 3]) -> BlockPos {
    CORE.offset(d)
}

struct Site {
    reg: Registry,
    world: World,
    state: FactoryState,
    chests: Containers,
    single_player: bool,
    now: u64,
}

fn source_spec() -> SiteSpec {
    SiteSpec {
        tier: 5,
        width: 1,
        priority: 0,
        kind: SiteKind::Source {
            kind: SourceKind::Free,
            max_output: 1000,
        },
    }
}

impl Site {
    fn open(store: Option<&mut DirStore>, single_player: bool) -> Self {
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
            single_player,
            now,
        }
    }

    fn flush(&mut self) {
        let events = self.world.drain_events();
        self.feed(&events);
    }

    fn feed(&mut self, events: &[WorldEvent]) {
        let back = if self.single_player {
            self.state
                .on_events_with_chests(&self.world, events, events, &mut self.chests)
        } else {
            self.state.on_events(&self.world, events, &mut self.chests)
        };
        assert!(back.is_empty());
    }

    fn put(&mut self, d: [i32; 3], name: &str) {
        let id = self.reg.lookup(&format!("base:{name}")).unwrap();
        self.world.set_block(at(d), id);
    }

    /// 核心、四个角壳、`layers` 层、四个稳定器、口（五档）与电缆，并接上免费电源。
    fn build(&mut self, layers: u8) {
        let f = &mut self.state.industry.shop.factory;
        f.set_site_terminals_for("test", &[(at(SOURCE), source_spec())]);
        self.put(CABLE, "cable_t5");
        self.put([0, 0, 0], "vault_core");
        for d in [[1, 0, 1], [1, 0, -1], [-1, 0, 1], [-1, 0, -1]] {
            self.put(d, "vault_shell");
        }
        for d in STABILIZERS {
            self.put(d, "vault_stabilizer");
        }
        for n in 1..=layers {
            self.layer(n);
        }
        self.put(PORT, "vault_port_t5");
        self.flush();
        self.power(1000);
    }

    fn layer(&mut self, n: u8) {
        self.put([0, i32::from(n), 0], &format!("vault_layer_t{n}"));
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

    fn reading(&self) -> mw_mod_endgame_site::TowerReading {
        let f = &self.state.industry.shop.factory;
        self.state.vault_towers.reading(f, CORE).unwrap()
    }

    /// 直接把塔的存量改成 `units` 单位（只有成形入网的塔才有储能可改）。
    fn set_stored(&mut self, units: u64) {
        let f = &mut self.state.industry.shop.factory;
        let i = f.power.site_store(at(PORT)).unwrap();
        f.plant.grid_mut().set_stored(i, units * 1000);
    }
}

fn both(test: impl Fn(&mut Site)) {
    for single_player in [false, true] {
        let mut s = Site::open(None, single_player);
        test(&mut s);
    }
}

#[test]
fn a_formed_tower_registers_the_first_port_as_a_store_sized_by_its_layers() {
    both(|s| {
        s.build(1);
        assert_eq!(s.state.vault_towers.count(), 1);
        let r = s.reading();
        assert_eq!((r.layers, r.capacity, r.stored), (1, 1_000_000_000, 0));
        assert_eq!(r.status, TowerStatus::Active);
        s.run(1000, 100_000);
        assert_eq!(s.reading().stored, 100_000);
    });
}

#[test]
fn adding_a_layer_keeps_the_stock_and_raises_the_capacity() {
    both(|s| {
        s.build(1);
        s.run(1000, 100_000);
        s.layer(2);
        s.flush();
        let r = s.reading();
        assert_eq!(
            (r.layers, r.capacity, r.stored),
            (2, 4_000_000_000, 100_000)
        );
        s.run(1000, 50_000);
        assert_eq!(s.reading().stored, 150_000);
        s.layer(3);
        s.flush();
        assert_eq!(s.reading().capacity, 16_000_000_000);
    });
}

#[test]
fn a_missing_stabilizer_stops_the_tower_and_keeps_the_stock() {
    both(|s| {
        s.build(1);
        s.run(1000, 100_000);
        s.world.set_block(at(STABILIZERS[0]), AIR);
        s.flush();
        assert_eq!(s.state.vault_towers.count(), 0);
        let r = s.reading();
        let c = at(STABILIZERS[0]);
        assert_eq!(
            r.status,
            TowerStatus::MissingStabilizers(vec![[c.x, c.y, c.z]])
        );
        assert_eq!(r.stored, 100_000);
        // 停止期间不再充电。
        s.run(1000, 50_000);
        assert_eq!(s.reading().stored, 100_000);
        s.put(STABILIZERS[0], "vault_stabilizer");
        s.flush();
        assert_eq!(s.reading().status, TowerStatus::Active);
        assert_eq!(s.reading().stored, 100_000);
        s.run(1000, 50_000);
        assert_eq!(s.reading().stored, 150_000);
    });
}

#[test]
fn removing_a_layer_below_the_stock_parks_the_tower_with_the_drain_hint() {
    both(|s| {
        s.build(3);
        s.set_stored(5_000_000_000);
        s.world.set_block(at([0, 3, 0]), AIR);
        s.flush();
        let r = s.reading();
        assert_eq!(
            (r.layers, r.capacity, r.stored),
            (2, 4_000_000_000, 5_000_000_000)
        );
        assert_eq!(r.status, TowerStatus::Overfull(1_000_000_000));
        assert_eq!(s.state.vault_towers.count(), 0);
        s.layer(3);
        s.flush();
        let r = s.reading();
        assert_eq!((r.layers, r.stored), (3, 5_000_000_000));
        assert_eq!(r.status, TowerStatus::Active);
    });
}

#[test]
fn breaking_the_core_keeps_the_stock_until_it_is_rebuilt() {
    both(|s| {
        s.build(2);
        s.run(1000, 100_000);
        s.world.set_block(CORE, AIR);
        s.flush();
        assert_eq!(s.state.vault_towers.count(), 0);
        assert!(s
            .state
            .vault_towers
            .reading(&s.state.industry.shop.factory, CORE)
            .is_none());
        s.put([0, 0, 0], "vault_core");
        s.flush();
        assert_eq!(s.reading().stored, 100_000);
    });
}

#[test]
fn the_tower_stock_survives_a_save_and_load() {
    let dir = std::env::temp_dir().join(format!("mw-vault-tower-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut s = Site::open(None, false);
    s.build(2);
    s.run(1000, 100_000);
    let mut store = DirStore::create(&dir, &s.reg, Default::default()).unwrap();
    store.begin_batch();
    assert!(s.state.save_domains(&mut store).is_empty());
    store.flush().unwrap();
    let mut r = Site::open(Some(&mut store), false);
    r.world = s.world;
    r.now = s.now;
    r.state.align(s.now, &mut store).unwrap();
    let f = &mut r.state.industry.shop.factory;
    f.set_site_terminals_for("test", &[(at(SOURCE), source_spec())]);
    r.feed(&[WorldEvent::ChunkLoaded(ChunkPos::new(0, 0, 0))]);
    let rd = r.reading();
    assert_eq!(
        (rd.layers, rd.capacity, rd.stored),
        (2, 4_000_000_000, 100_000)
    );
    r.power(1000);
    r.run(1000, 50_000);
    assert_eq!(r.reading().stored, 150_000);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_blueprint_is_offered_only_when_the_registry_has_the_blocks() {
    let reg = Registry::new();
    assert!(VaultSite::blueprint(&reg).is_none());
}
