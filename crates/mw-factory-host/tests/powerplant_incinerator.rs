//! 大型焚烧炉（单机与服务端共用 `FactoryState`）：结构成形后从物料入口取废料，发电口把能量放进电网，
//! 出灰进出料口；拆掉一格结构，发电源撤掉；同样输入在不同步长下得到同样的账；存档读回后接着烧。
//!
//! 手算：废料热值取自分片 `power-waste-to-power`，大型焚烧炉效率 55%：塑料边角 600×55% = 330 单位，
//! 秸秆 80×55% = 44 单位。两个三档能量口各 270 单位/秒，发电缓冲各放 10 秒，合计最多 5,400,000 毫单位。
//! 十份塑料边角共 3,300,000 毫单位，放得下，约 6.1 秒烧完；十份固体出 1 份灰。

use mw_factory_host::FactoryState;
use mw_mod_logistics::site::Containers;
use mw_save::{ChunkStore, DirStore};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, WorldEvent, AIR};

const O: BlockPos = BlockPos::new(2, 4, 8);

fn at(d: [i32; 3]) -> BlockPos {
    O.offset(d)
}

const ITEM_IN: [i32; 3] = [-1, 0, 1];
const ASH_OUT: [i32; 3] = [0, -1, 1];
const POWER_A: [i32; 3] = [1, 0, 1];
const POWER_B: [i32; 3] = [0, 0, 2];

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

    fn flush(&mut self) {
        assert!(self.flush_dropping().is_empty());
    }

    /// 单机的事件入口：同一批事件走 `on_events_with_chests`。
    fn flush_single_player(&mut self) {
        let events = self.world.drain_events();
        let back =
            self.state
                .on_events_with_chests(&self.world, &events, &events, &mut self.chests);
        assert!(back.is_empty());
    }

    fn flush_dropping(&mut self) -> Vec<mw_machine::Dropped> {
        let events = self.world.drain_events();
        self.state.on_events(&self.world, &events, &mut self.chests)
    }

    fn put(&mut self, d: [i32; 3], name: &str) {
        let id = self.reg.lookup(&format!("base:{name}")).unwrap();
        self.world.set_block(at(d), id);
    }

    /// 3×3×3 炉体的表面（y 为 2 至 4 只有后侧中间一列，是烟囱）：控制器在前面中心，口方块放在蓝图的口位置，其余是内衬，中心空着。
    fn build(&mut self) {
        for x in -1..=1 {
            for y in -1..=4 {
                for z in 0..=2 {
                    if (x, y, z) != (0, 0, 1) && (y <= 1 || (x, z) == (0, 2)) {
                        self.put([x, y, z], "incinerator_large_liner_t3");
                    }
                }
            }
        }
        self.put([0, 0, 0], "incinerator_large_controller_t3");
        self.put(ITEM_IN, "port_item_in");
        self.put(ASH_OUT, "port_item_out");
        self.put(POWER_A, "port_energy_t3");
        self.put(POWER_B, "port_energy_t3");
        self.flush();
    }

    fn insert(&mut self, d: [i32; 3], key: &str, n: u32) -> u32 {
        let id = self.state.industry.items().id(key).unwrap().0;
        let put = |m: &mut mw_machine::Machine| m.input.insert(id, n);
        self.state.industry.with_machine(at(d), put).unwrap()
    }

    fn count(&self, d: [i32; 3], out: bool, key: &str) -> u32 {
        let id = self.state.industry.items().id(key).unwrap().0;
        let read = |m: &mw_machine::Machine| {
            if out {
                m.output.count(id)
            } else {
                m.input.count(id)
            }
        };
        self.state.industry.read_machine(at(d), read).unwrap()
    }

    fn run(&mut self, step_ms: u64, ms: u64) {
        for _ in 0..ms / step_ms {
            self.state.advance(step_ms).unwrap();
            self.now += step_ms;
        }
    }

    /// 电网里全部发电缓冲的合计（毫单位）。
    fn buffered(&self) -> u64 {
        let grid = self.state.industry.shop.factory.plant.grid();
        (0..grid.spec().sources.len()).map(|i| grid.fuel(i)).sum()
    }

    /// 账目：发电缓冲、入口口里剩的塑料边角与秸秆、出料口的灰。
    fn ledger(&self) -> [u64; 4] {
        [
            self.buffered(),
            u64::from(self.count(ITEM_IN, false, "plastic_scrap")),
            u64::from(self.count(ITEM_IN, false, "straw")),
            u64::from(self.count(ASH_OUT, true, "ash")),
        ]
    }
}

fn burn(step_ms: u64) -> [u64; 4] {
    let mut s = Site::open(None);
    s.build();
    assert_eq!(s.state.powerplants.count(), 1);
    s.state.advance(50).unwrap();
    assert_eq!(s.insert(ITEM_IN, "plastic_scrap", 10), 10);
    s.run(step_ms, 10_000);
    s.ledger()
}

#[test]
fn a_formed_incinerator_turns_waste_into_buffered_power_and_ash() {
    let [fuel, plastic, straw, ash] = burn(50);
    assert_eq!(fuel, 3_300_000, "十份塑料边角 10×330 单位");
    assert_eq!((plastic, straw, ash), (0, 0, 1));
}

#[test]
fn the_ledger_does_not_depend_on_the_step() {
    let fine = burn(10);
    assert_eq!(burn(50), fine);
    assert_eq!(burn(250), fine);
    assert_eq!(burn(1000), fine);
}

#[test]
fn a_full_buffer_stops_the_furnace_and_keeps_the_rest_of_the_waste() {
    let mut s = Site::open(None);
    s.build();
    // 缓冲最多 5,400,000：塑料边角每份 330,000，到第 17 份放不下，剩下的留在入口口里。
    assert_eq!(s.insert(ITEM_IN, "plastic_scrap", 64), 64);
    s.run(50, 30_000);
    let [fuel, plastic, ..] = s.ledger();
    assert_eq!(fuel, 5_400_000);
    assert_eq!(plastic, 64 - 17, "已取走 17 份，其中最后一份只烧了一部分");
    assert!(s.state.industry.shop.factory.plant.grid().fuel(0) <= 2_700_000);
}

#[test]
fn breaking_the_structure_retires_the_sources_and_rebuilding_starts_fresh() {
    let mut s = Site::open(None);
    s.build();
    assert_eq!(s.insert(ITEM_IN, "straw", 10), 10);
    s.run(50, 2_000);
    assert!(s.buffered() > 0);
    s.world.set_block(at([1, 1, 1]), AIR);
    s.flush();
    assert_eq!(s.state.powerplants.count(), 0);
    assert_eq!(s.buffered(), 0, "发电源已撤掉，缓冲随之收回");
    let liner = s.reg.lookup("base:incinerator_large_liner_t3").unwrap();
    s.world.set_block(at([1, 1, 1]), liner);
    s.flush();
    assert_eq!(s.state.powerplants.count(), 1);
}

#[test]
fn a_lone_controller_with_no_waste_port_is_not_a_plant() {
    let mut s = Site::open(None);
    s.build();
    // 把物料入口换成内衬：结构仍成形，但没有任何废料入口，设备不运转。
    let liner = s.reg.lookup("base:incinerator_large_liner_t3").unwrap();
    s.world.set_block(at(ITEM_IN), liner);
    // 拆掉的口机器退回自己的方块物品。
    assert_eq!(s.flush_dropping().len(), 1);
    assert_eq!(s.state.powerplants.count(), 0);
}

#[test]
fn the_plant_survives_a_save_and_load_and_keeps_burning() {
    let dir = std::env::temp_dir().join(format!("mw-plant-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut s = Site::open(None);
    s.build();
    assert_eq!(s.insert(ITEM_IN, "plastic_scrap", 12), 12);
    s.run(50, 3_000);
    let before = s.ledger();
    assert!(before[0] > 0 && before[1] < 12);
    let mut store = DirStore::create(&dir, &s.reg, Default::default()).unwrap();
    store.begin_batch();
    assert!(s.state.save_domains(&mut store).is_empty());
    store.flush().unwrap();
    let mut r = Site::open(Some(&mut store));
    r.world = s.world;
    r.now = s.now;
    r.state.align(s.now, &mut store).unwrap();
    let events = [WorldEvent::ChunkLoaded(ChunkPos::new(0, 0, 0))];
    r.state.on_events(&r.world, &events, &mut r.chests);
    assert_eq!(r.state.powerplants.count(), 1);
    assert_eq!(r.ledger(), before, "读档后账目不变");
    // 接着烧：和不存档一路烧到底的结果一样。
    r.run(50, 7_000);
    let mut straight = Site::open(None);
    straight.build();
    straight.insert(ITEM_IN, "plastic_scrap", 12);
    straight.run(50, 10_000);
    assert_eq!(r.ledger(), straight.ledger());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_machine_on_the_power_port_runs_on_burning_waste_and_nothing_else() {
    let mut s = Site::open(None);
    s.build();
    // 能量口接电缆再接粉碎机，都是三档：粉碎机每批 2 矿出 3 粉，4 件铜矿两批共 6 粉。
    s.put([2, 0, 1], "cable_t3");
    s.put([3, 0, 1], "crusher_t3");
    s.flush();
    assert_eq!(s.insert(ITEM_IN, "straw", 30), 30);
    let ore = s.state.industry.items().id("copper_ore").unwrap().0;
    let dust = s.state.industry.items().id("copper_dust").unwrap().0;
    let put = |m: &mut mw_machine::Machine| m.input.insert(ore, 4);
    assert_eq!(
        s.state.industry.with_machine(at([3, 0, 1]), put).unwrap(),
        4
    );
    s.run(50, 20_000);
    let made = s
        .state
        .industry
        .read_machine(at([3, 0, 1]), |m| m.output.count(dust))
        .unwrap();
    assert_eq!(made, 6, "粉碎机靠焚烧炉的电做完两批");
    // 三十份秸秆共 30×44 = 1320 单位全进了缓冲（放得下），机器两批各用 80 单位（配方 `crush_copper_ore`），缓冲里剩 1160 单位。
    assert_eq!(s.count(ITEM_IN, false, "straw"), 0);
    assert_eq!(s.buffered(), 1_160_000);
}

#[test]
fn without_waste_the_plant_gives_no_power() {
    let mut s = Site::open(None);
    s.build();
    s.put([2, 0, 1], "cable_t3");
    s.put([3, 0, 1], "crusher_t3");
    s.flush();
    let ore = s.state.industry.items().id("copper_ore").unwrap().0;
    let dust = s.state.industry.items().id("copper_dust").unwrap().0;
    s.state
        .industry
        .with_machine(at([3, 0, 1]), |m| m.input.insert(ore, 4))
        .unwrap();
    s.run(50, 10_000);
    let made = s
        .state
        .industry
        .read_machine(at([3, 0, 1]), |m| m.output.count(dust))
        .unwrap();
    assert_eq!(made, 0);
}

#[test]
fn the_single_player_event_path_forms_the_plant_too() {
    let mut s = Site::open(None);
    s.build();
    // 上面 build 走服务端入口；这里把同样的方块再经单机入口拆掉重搭一遍，成形数要回到 1。
    s.put([0, 0, 0], "incinerator_large_liner_t3");
    s.flush_single_player();
    assert_eq!(s.state.powerplants.count(), 0);
    s.put([0, 0, 0], "incinerator_large_controller_t3");
    s.flush_single_player();
    assert_eq!(s.state.powerplants.count(), 1);
}
