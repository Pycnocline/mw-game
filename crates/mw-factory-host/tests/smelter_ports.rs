//! 工厂线宿主的冶炼耗材口、排放口与炉衬格（单机与服务端共用 `FactoryState`）。
//! 手算：升温到 1000 度需 10 秒，一批 4 秒，三批接续、第 22 秒完工；第 1 批开工扣 1 块耐火砖；
//! 每批出 2 热锭、1 炉渣与 1 烟尘；耗材口按“炉里备 1 块”补砖。

use mw_factory_host::FactoryState;
use mw_mod_logistics::site::Containers;
use mw_save::{ChunkStore, DirStore};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, WorldEvent, AIR};

const O: BlockPos = BlockPos::new(2, 4, 8);

fn at(d: [i32; 3]) -> BlockPos {
    O.offset(d)
}

const SUPPLY: [i32; 3] = [-1, 0, 0];
const EXHAUST: [i32; 3] = [-1, 1, 0];
const IN: [i32; 3] = [0, 0, -1];
const OUT: [i32; 3] = [4, 0, 0];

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
        let events = self.world.drain_events();
        let dropped = self.state.on_events(&self.world, &events, &mut self.chests);
        assert!(dropped.is_empty());
    }

    fn put(&mut self, d: [i32; 3], name: &str) {
        let id = self.reg.lookup(&format!("base:{name}")).unwrap();
        self.world.set_block(at(d), id);
    }

    /// 三节炉膛，背面入口口、端盖出料口，控制器背向炉膛一侧是耗材口、其上方是排放口，电缆接一档发电机。
    fn build(&mut self) {
        self.put([0, 0, 0], "smelter_controller_t1");
        for d in [[0, -1, 0], [0, 1, 0]] {
            self.put(d, "shell_t1");
        }
        for (d, name) in [
            (IN, "port_item_in"),
            (OUT, "port_item_out"),
            (SUPPLY, "port_supply"),
            (EXHAUST, "port_exhaust"),
            ([0, 0, 1], "port_energy_t1"),
            ([0, 0, 2], "cable"),
            ([0, 0, 3], "generator"),
        ] {
            self.put(d, name);
        }
        for k in 1..=3 {
            self.put([k, 0, 0], "smelter_chamber");
            for d in [[k, 1, 0], [k, -1, 0], [k, 0, 1], [k, 0, -1]] {
                self.put(d, "shell_t1");
            }
        }
        self.flush();
        assert_eq!(self.state.industry.add_fuel(at([0, 0, 3]), "coal", 64), 64);
    }

    fn insert(&mut self, d: [i32; 3], key: &str, n: u32) -> u32 {
        let id = self.state.industry.items().id(key).unwrap().0;
        let put = |m: &mut mw_machine::Machine| m.input.insert(id, n);
        self.state.industry.with_machine(at(d), put).unwrap()
    }

    fn order(&mut self, batches: u32, deg: u32) -> Result<Vec<u8>, String> {
        let (x, y, z) = (O.x, O.y, O.z);
        let line = format!("furnace_order {x} {y} {z} {batches} {deg}");
        self.state.thermal.command(self.now, line.as_bytes())
    }

    fn run(&mut self, step_ms: u64, secs: u64) {
        for _ in 0..secs * 1000 / step_ms {
            self.state.advance(step_ms).unwrap();
            self.now += step_ms;
        }
    }

    fn count(&mut self, d: [i32; 3], out: bool, key: &str) -> u32 {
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

    /// 账目：交付批数、炉里的砖、耗材口里的砖、排放口烟尘、出料口热铁锭、出料口炉渣。
    fn ledger(&mut self) -> [u32; 6] {
        let f = self.state.thermal.snapshot().0[0].clone();
        [
            f.delivered as u32,
            f.bricks,
            self.count(SUPPLY, false, "refractory_brick"),
            self.count(EXHAUST, true, "soot"),
            self.count(OUT, true, "hot_iron_ingot"),
            self.count(OUT, true, "slag"),
        ]
    }
}

fn run_line(step_ms: u64) -> [u32; 6] {
    let mut s = Site::open(None);
    s.build();
    assert_eq!(s.insert(SUPPLY, "refractory_brick", 3), 3);
    assert_eq!(s.insert(IN, "iron_ore", 9), 9);
    s.order(3, 1000).unwrap();
    s.run(step_ms, 60);
    s.ledger()
}

#[test]
fn three_batches_use_one_brick_and_leave_three_soot_the_same_for_any_step() {
    let a = run_line(250);
    // 3 批、3 件烟尘；6 热铁锭、3 炉渣；3 块砖 = 已扣 1 + 炉里备 1 + 耗材口 1。
    assert_eq!(a, [3, 1, 1, 3, 6, 3]);
    assert_eq!(a, run_line(100));
    assert_eq!(a, run_line(500));
}

#[test]
fn the_liner_limit_applies_on_the_host_and_a_full_exhaust_port_holds_new_batches_back() {
    let mut s = Site::open(None);
    s.build();
    assert_eq!(s.insert(SUPPLY, "liner_t1", 1), 1);
    // 一档炉衬最高 2000 度。
    assert!(s.order(1, 2500).is_err());
    assert!(s.order(1, 2000).is_ok());
    // 排放口先放 63 件烟尘，只剩 1 格：第一批放行，第二批要 2 格被挡住。
    assert_eq!(s.insert(SUPPLY, "refractory_brick", 1), 1);
    let soot = s.state.industry.items().id("soot").unwrap().0;
    let fill = |m: &mut mw_machine::Machine| m.output.insert(soot, 63);
    s.state.industry.with_machine(at(EXHAUST), fill).unwrap();
    assert_eq!(s.insert(IN, "iron_ore", 9), 9);
    s.order(3, 1000).unwrap();
    s.run(250, 90);
    let f = s.state.thermal.snapshot().0[0].clone();
    assert_eq!((f.delivered, f.loaded, f.queued), (1, 0, 2));
    assert_eq!(f.blocked.as_deref(), Some("ExhaustFull"));
    assert_eq!(s.count(IN, false, "iron_ore"), 6);
}

#[test]
fn bricks_and_held_soot_survive_a_save_and_the_run_finishes_the_same_way() {
    let dir = std::env::temp_dir().join(format!("mw-host-ports-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut s = Site::open(None);
    s.build();
    assert_eq!(s.insert(SUPPLY, "refractory_brick", 2), 2);
    assert_eq!(s.insert(IN, "iron_ore", 3), 3);
    s.order(1, 1000).unwrap();
    // 12 秒：批已开工（砖已扣）、尚未交付。
    s.run(250, 12);
    assert_eq!(s.state.thermal.snapshot().0[0].loaded, 1);
    let mut store = DirStore::create(&dir, &s.reg, Default::default()).unwrap();
    store.begin_batch();
    assert!(s.state.save_domains(&mut store).is_empty());
    store.flush().unwrap();
    let before = s.ledger();
    let mut r = Site::open(Some(&mut store));
    r.world = s.world;
    r.now = s.now;
    r.state.align(s.now, &mut store).unwrap();
    let events = [WorldEvent::ChunkLoaded(ChunkPos::new(0, 0, 0))];
    r.state.on_events(&r.world, &events, &mut r.chests);
    assert_eq!(r.ledger()[1..3], before[1..3], "砖不会被扣或补第二次");
    r.state.industry.add_fuel(at([0, 0, 3]), "coal", 64);
    r.run(250, 20);
    // 批在第 14 秒交付：2 块热铁锭、1 炉渣、1 烟尘；2 块砖 = 已扣 1 + 炉里 1 + 耗材口 0。
    assert_eq!(r.ledger(), [1, 1, 0, 1, 2, 1]);
    let _ = std::fs::remove_dir_all(&dir);
}
