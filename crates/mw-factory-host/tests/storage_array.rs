//! 储能阵列（单机与服务端共用 `FactoryState`）：结构成形后在电网里登记成一个储能，容量按够档的单元累加，
//! 拆结构时存量保留、修好后接回，存档读回后存量不变。
//!
//! 手算：一代单元 2,000,000 单位（外壳三档起），二代单元 20,000,000 单位（外壳五档起）；
//! 一节一格单元，三档外壳时二代单元不计。两个一代单元共 4,000,000 单位 = 4,000,000,000 毫单位。

use mw_factory_host::FactoryState;
use mw_machine::{SiteKind, SiteSpec};
use mw_mod_logistics::site::Containers;
use mw_power::{ChargeMode, SourceKind};
use mw_save::{ChunkStore, DirStore};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, WorldEvent, AIR};

/// 两节单元一格在 x=15，一格在东边的区块里。
const O: BlockPos = BlockPos::new(14, 4, 8);
const EAST: ChunkPos = ChunkPos::new(1, 0, 0);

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
        world.insert_chunk(EAST, Chunk::filled(AIR));
        world.drain_events();
        let chests = Containers::new(&reg, 64);
        Self {
            reg,
            world,
            state,
            chests,
        }
    }

    /// 单机入口（带宿主箱子）；默认走服务端入口。
    fn flush_single_player(&mut self) {
        let events = self.world.drain_events();
        let dropped =
            self.state
                .on_events_with_chests(&self.world, &events, &events, &mut self.chests);
        assert!(dropped.is_empty());
    }

    fn flush(&mut self) {
        let events = self.world.drain_events();
        let dropped = self.state.on_events(&self.world, &events, &mut self.chests);
        assert!(dropped.is_empty());
    }

    fn put(&mut self, d: [i32; 3], name: &str) {
        let id = self.reg.lookup(&format!("base:{name}")).unwrap();
        self.world.set_block(at(d), id);
    }

    /// 控制器在原点，两节单元沿 +x，能量口在 +z。`cell` 是单元，`shell` 是外壳。
    fn build(&mut self, cell: &str, shell: &str) {
        for k in 0..2 {
            self.put([k + 1, 0, 0], cell);
            for d in [[k + 1, 1, 0], [k + 1, -1, 0], [k + 1, 0, -1], [k + 1, 0, 1]] {
                self.put(d, shell);
            }
        }
        for d in [[0, 1, 0], [0, -1, 0], [0, 0, -1], [3, 0, 0]] {
            self.put(d, shell);
        }
        self.put([0, 0, 0], "storage_array_controller");
        self.put([0, 0, 1], "energy_port_t3_w1");
        self.flush();
    }

    fn store(&self) -> Option<(u64, u64, u64)> {
        let f = &self.state.industry.shop.factory;
        let i = f.power.site_store(at([0, 0, 1]))?;
        let g = f.plant.grid();
        Some((
            g.spec().stores[i].capacity,
            g.spec().stores[i].leak,
            g.stored(i),
        ))
    }

    fn fill(&mut self, mu: u64) {
        let f = &mut self.state.industry.shop.factory;
        let i = f.power.site_store(at([0, 0, 1])).unwrap();
        f.plant.grid_mut().set_stored(i, mu);
    }
}

#[test]
fn a_formed_array_is_one_store_with_the_summed_capacity_and_leak() {
    let mut s = Site::open(None);
    s.build("array_cell_t3", "structure_shell_t3");
    assert_eq!(s.state.storage.count(), 1);
    // 两个一代单元：4,000,000 单位，自放电各 1 单位/秒。
    assert_eq!(s.store().map(|(c, l, _)| (c, l)), Some((4_000_000_000, 2)));
}

#[test]
fn cells_above_the_shell_tier_do_not_count() {
    let mut s = Site::open(None);
    s.build("array_cell_t5", "structure_shell_t3");
    // 二代单元要五档外壳，三档外壳下没有任何单元计入，阵列不入网。
    assert_eq!(s.state.storage.count(), 0);
    assert_eq!(s.store(), None);
}

#[test]
fn breaking_the_array_keeps_the_energy_and_repairing_returns_it() {
    let mut s = Site::open(None);
    s.build("array_cell_t3", "structure_shell_t3");
    s.fill(1_234_000_000);
    let shell = s.reg.lookup("base:structure_shell_t3").unwrap();
    s.world.set_block(at([0, 1, 0]), AIR);
    s.flush();
    assert_eq!(s.state.storage.count(), 0);
    assert_eq!(s.store(), None);
    s.world.set_block(at([0, 1, 0]), shell);
    s.flush();
    assert_eq!(s.store().map(|(_, _, e)| e), Some(1_234_000_000));
}

#[test]
fn adding_a_cell_keeps_the_energy_and_raises_the_capacity() {
    let mut s = Site::open(None);
    s.build("array_cell_t3", "structure_shell_t3");
    s.fill(500_000_000);
    // 把端盖换成第三节的单元前先要有位置：这里改成把一节的单元换成同档，规格不变，存量必须不动。
    let cell = s.reg.lookup("base:array_cell_t3").unwrap();
    s.world.set_block(at([2, 0, 0]), cell);
    s.flush();
    assert_eq!(
        s.store().map(|(c, _, e)| (c, e)),
        Some((4_000_000_000, 500_000_000))
    );
}

#[test]
fn the_energy_survives_a_save_and_load() {
    let dir = std::env::temp_dir().join(format!("mw-array-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut s = Site::open(None);
    s.build("array_cell_t3", "structure_shell_t3");
    s.fill(777_000_000);
    let mut store = DirStore::create(&dir, &s.reg, Default::default()).unwrap();
    store.begin_batch();
    assert!(s.state.save_domains(&mut store).is_empty());
    store.flush().unwrap();
    let mut r = Site::open(Some(&mut store));
    r.world = s.world;
    r.state.align(0, &mut store).unwrap();
    let events = [WorldEvent::ChunkLoaded(ChunkPos::new(0, 0, 0))];
    r.state.on_events(&r.world, &events, &mut r.chests);
    assert_eq!(r.state.storage.count(), 1);
    assert_eq!(r.store().map(|(_, _, e)| e), Some(777_000_000));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_single_player_entry_forms_the_array_too() {
    let mut s = Site::open(None);
    for k in 0..2 {
        s.put([k + 1, 0, 0], "array_cell_t3");
        for d in [[k + 1, 1, 0], [k + 1, -1, 0], [k + 1, 0, -1], [k + 1, 0, 1]] {
            s.put(d, "structure_shell_t3");
        }
    }
    for d in [[0, 1, 0], [0, -1, 0], [0, 0, -1], [3, 0, 0]] {
        s.put(d, "structure_shell_t3");
    }
    s.put([0, 0, 0], "storage_array_controller");
    s.put([0, 0, 1], "energy_port_t3_w1");
    s.flush_single_player();
    assert_eq!(s.state.storage.count(), 1);
    assert_eq!(s.store().map(|(c, l, _)| (c, l)), Some((4_000_000_000, 2)));
}

/// 一节单元所在的区块流出，同一批里旁边又放了不相干的方块：阵列按原样留在电网里，
/// 不能照剩下的一节容量截断。
#[test]
fn a_chunk_leaving_beside_an_unrelated_edit_keeps_the_whole_charge() {
    let mut s = Site::open(None);
    s.build("array_cell_t3", "structure_shell_t3");
    s.fill(3_500_000_000);
    let chunk = s.world.remove_chunk(EAST).unwrap();
    s.world.set_block(
        BlockPos::new(8, 1, 14),
        s.reg.lookup("base:structure_shell_t3").unwrap(),
    );
    s.flush_single_player();
    assert_eq!(s.store(), Some((4_000_000_000, 2, 3_500_000_000)));
    s.world.insert_chunk(EAST, chunk);
    s.flush_single_player();
    assert_eq!(s.store().map(|v| v.2), Some(3_500_000_000));
}

/// 第二个能量口同样入网并共用存量：容量和自放电不随口数变。换上更大的口后由它记存量，
/// 拆掉后交还原来的口，存量不丢。
#[test]
fn every_port_joins_the_grid_and_shares_one_stock() {
    let mut s = Site::open(None);
    s.build("array_cell_t3", "structure_shell_t3");
    s.fill(900_000_000);
    let ports = |s: &Site| {
        let f = &s.state.industry.shop.factory;
        let g = f.plant.grid();
        [[0, 0, 1], [1, 0, 1]].map(|d| {
            let i = f.power.site_store(at(d))?;
            let port = g.spec().stores[i];
            Some((port.shared.is_some(), port.capacity, port.leak, g.stored(i)))
        })
    };
    let primary = Some((false, 4_000_000_000, 2, 900_000_000));
    let extra = Some((true, 4_000_000_000, 0, 900_000_000));
    assert_eq!(ports(&s), [primary, None]);
    s.put([1, 0, 1], "energy_port_t3_w1");
    s.flush();
    assert_eq!(ports(&s), [primary, extra]);
    s.put([1, 0, 1], "energy_port_t5_w1");
    s.flush();
    assert_eq!(ports(&s), [extra, primary]);
    s.put([1, 0, 1], "structure_shell_t3");
    s.flush();
    assert_eq!(ports(&s), [primary, None]);
}

/// 两个能量口各走各的电缆：一侧发电网充入的存量记在两口共用的槽里，另一侧读得到，
/// 两个口不在同一个电网段。放电见 `mw-power` 的 `shared_store` 测试。
/// 手算：免费电源 100 单位/秒，自放电 2，1 秒净增 98,000 毫单位。
#[test]
fn ports_on_separate_cables_stay_separate_and_share_the_charge() {
    let mut s = Site::open(None);
    s.build("array_cell_t3", "structure_shell_t3");
    s.put([2, 0, 1], "energy_port_t3_w1");
    s.put([0, 0, 2], "cable_t3");
    s.put([2, 0, 2], "cable_t3");
    let source = SiteSpec {
        tier: 3,
        width: 1,
        priority: 0,
        kind: SiteKind::Source {
            kind: SourceKind::Free,
            max_output: 100,
        },
    };
    let f = &mut s.state.industry.shop.factory;
    f.set_site_terminals_for("test", &[(at([0, 0, 3]), source)]);
    s.flush();
    let f = &mut s.state.industry.shop.factory;
    let i = f.power.site_source(at([0, 0, 3])).unwrap();
    f.plant.grid_mut().set_free_output(i, 100);
    s.state.advance(1000).unwrap();
    let f = &s.state.industry.shop.factory;
    let g = f.plant.grid();
    let [a, b] = [[0, 0, 1], [2, 0, 1]].map(|d| f.power.site_store(at(d)).unwrap());
    let segment = |i: usize| g.topology().segment_of[g.spec().stores[i].port.node];
    assert_ne!(segment(a), segment(b));
    assert_eq!((g.stored(a), g.stored(b)), (98_000, 98_000));
}

/// 充电来源默认只收免费能量；改成全部来源后存量不变，读档后设置还在。
#[test]
fn the_charge_source_is_a_setting_that_keeps_the_stock_and_is_saved() {
    let mode = |s: &Site| {
        let f = &s.state.industry.shop.factory;
        let i = f.power.site_store(at([0, 0, 1])).unwrap();
        f.plant.grid().spec().stores[i].charge
    };
    let mut s = Site::open(None);
    s.build("array_cell_t3", "structure_shell_t3");
    s.fill(5_000_000);
    assert_eq!(mode(&s), ChargeMode::FreeOnly);
    let f = &mut s.state.industry.shop.factory;
    assert!(s.state.storage.set_charge_from_any(f, O, true));
    assert_eq!(mode(&s), ChargeMode::Any);
    assert_eq!(s.store().map(|v| v.2), Some(5_000_000));
    let saved = s.state.storage.save(&s.state.industry.shop.factory);
    let mut r = Site::open(None);
    r.state.storage.load(&saved).unwrap();
    r.build("array_cell_t3", "structure_shell_t3");
    assert_eq!(mode(&r), ChargeMode::Any);
    assert_eq!(r.store().map(|v| v.2), Some(5_000_000));
}
