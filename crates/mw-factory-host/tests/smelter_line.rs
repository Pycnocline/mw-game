//! 工厂线宿主的冶炼线（单机与服务端共用 `FactoryState`）：矿与冷却液经管入炉，热锭与炉渣到出料口，
//! 热锭经管入冷却器出锭；数量守恒、步长无关、存档读回一致。预期值由配方比例手算：
//! 每批 3 矿出 2 热锭加 1 炉渣、耗冷却液 10 毫升，工时 4 秒；升温到 1000 度需 10 秒，
//! 三批各 4 秒接续，第 22 秒完工；冷却器每块热锭 5 秒、30 毫升。

use mw_factory_host::FactoryState;
use mw_mod_logistics::site::Containers;
use mw_save::{ChunkStore, DirStore};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, WorldEvent, AIR};

/// 方块表：机器、机器壳、物流方块与窑炉结构方块，与注册表在单机、服务端的内容一致（顺序不影响本试验）。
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

const O: BlockPos = BlockPos::new(2, 4, 8);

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
        let reg = registry();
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

    /// 与单机试验同一布局：三节炉膛，背面入口口、端盖出料口、顶上流体入口口，
    /// 出料口经两节管进二档冷却器，冷却器另有电与冷却液罐；矿由测试直接放进入口口（矿箱入管的路径见单机试验）。
    fn build(&mut self, coolant_ml: u32) {
        self.put([0, 0, 0], "smelter_controller_t1");
        self.put([0, -1, 0], "shell_t1");
        self.put([0, 1, 0], "port_fluid_in_t1");
        self.put([0, 0, -1], "port_item_in");
        self.put([0, 0, 1], "port_energy_t1");
        for k in 1..=3 {
            self.put([k, 0, 0], "smelter_chamber");
            for d in [[k, 1, 0], [k, -1, 0], [k, 0, 1], [k, 0, -1]] {
                self.put(d, "shell_t1");
            }
        }
        self.put([4, 0, 0], "port_item_out");
        for (d, name) in [
            ([0, 0, 2], "cable"),
            ([0, 0, 3], "generator"),
            ([5, 0, 0], "pipe_t0"),
            ([6, 0, 0], "pipe_t0"),
            ([7, 0, 0], "cooler_t2"),
            ([7, 0, 1], "cable_t2"),
            ([7, 0, 2], "generator_t2"),
            ([8, 0, 0], "fluid_pipe_t0"),
            ([9, 0, 0], "tank"),
            ([0, 2, 0], "fluid_pipe_t0"),
            ([0, 3, 0], "tank"),
        ] {
            self.put(d, name);
        }
        self.flush();
        assert!(self
            .state
            .conduits
            .set_arrow(&self.world, at([6, 0, 0]), at([7, 0, 0])));
        // 化工表第 14 号是冷却液（分片冷却器条目）；用流体键核对，不硬编码到别处。
        let coolant = 14;
        assert_eq!(self.state.industry.fluid_key(coolant), Some("coolant"));
        for (d, ml) in [([9, 0, 0], 1000), ([0, 3, 0], coolant_ml)] {
            let tank = self.chests.tanks().tank_at(&self.world, at(d)).unwrap();
            tank.write().unwrap().fill(coolant, ml).unwrap();
        }
        for (d, name, n) in [([0, 0, 3], "coal", 64), ([7, 0, 2], "coal", 64)] {
            assert_eq!(self.state.industry.add_fuel(at(d), name, n), n);
        }
    }

    /// 把矿放进入口口；口只收映射矿，返回实际收下的件数。
    fn stock(&mut self, key: &str, n: u32) -> u32 {
        let id = self.state.industry.items().id(key).unwrap().0;
        let put = |m: &mut mw_machine::Machine| m.input.insert(id, n);
        self.state
            .industry
            .with_machine(at([0, 0, -1]), put)
            .unwrap()
    }

    fn fire(&mut self, batches: u32) {
        let (x, y, z) = (O.x, O.y, O.z);
        for line in [
            format!("furnace_bricks {x} {y} {z} 1"),
            format!("furnace_order {x} {y} {z} {batches} 1000"),
        ] {
            self.state
                .thermal
                .command(self.now, line.as_bytes())
                .unwrap();
        }
    }

    /// 推进 `secs` 秒游戏时间，每步 `step_ms` 毫秒。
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

    /// 终态摘要：交付批数、热锭、炉渣、铁锭、铜锭、冷却器里的炉渣、入口口冷却液、管内在途。
    fn summary(&mut self) -> [u32; 8] {
        let (out, cooler) = ([4, 0, 0], [7, 0, 0]);
        let hot =
            self.count(out, true, "hot_iron_ingot") + self.count(out, true, "hot_copper_ingot");
        let ml = self
            .state
            .industry
            .read_machine(at([0, 1, 0]), |m| m.tanks_in[0].read().unwrap().amount())
            .unwrap();
        [
            self.state.thermal.snapshot().0[0].delivered as u32,
            hot,
            self.count(out, true, "slag"),
            self.count(cooler, true, "iron_ingot"),
            self.count(cooler, true, "copper_ingot"),
            self.count(cooler, false, "slag"),
            ml,
            self.state.industry.pipes().in_transit(),
        ]
    }
}

fn line(step_ms: u64) -> [u32; 8] {
    let mut s = Site::open(None);
    s.build(100);
    assert_eq!((s.stock("iron_ore", 6), s.stock("copper_ore", 3)), (6, 3));
    s.fire(3);
    s.run(step_ms, 90);
    s.summary()
}

#[test]
fn ore_and_coolant_go_in_hot_ingots_and_slag_come_out_and_the_cooler_makes_ingots() {
    let r = line(250);
    // 三批交付，出料口已被管清空；铁锭 2 批 x 2 = 4，铜锭 1 批 x 2 = 2；管内无货。
    assert_eq!((r[0], r[1], r[2], r[3], r[4], r[7]), (3, 0, 0, 4, 2, 0));
    // 炉渣 3 批 x 1 = 3 块随同一条管进了冷却器的入料库存（没有标签过滤，待设计）。
    assert_eq!(r[5], 3);
    // 灌 100 毫升，三批各 10 毫升，入口口罐里剩 70。
    assert_eq!(r[6], 70);
}

#[test]
fn different_step_lengths_give_the_same_state() {
    assert_eq!(line(100), line(500));
}

#[test]
fn a_saved_run_reopens_with_the_same_goods_and_finishes_the_same_way() {
    let dir = std::env::temp_dir().join(format!("mw-factory-host-smelter-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut s = Site::open(None);
    s.build(100);
    assert_eq!(s.stock("iron_ore", 3), 3);
    s.fire(1);
    // 12 秒：升温 10 秒，批已开工（扣了 10 毫升冷却液）、尚未交付。
    s.run(250, 12);
    assert_eq!(s.state.thermal.snapshot().0[0].loaded, 1);
    let mut store = DirStore::create(&dir, &s.reg, Default::default()).unwrap();
    store.begin_batch();
    assert!(s.state.save_domains(&mut store).is_empty());
    store.flush().unwrap();
    let before = s.summary();
    // 同一份世界、同一时钟重开，对齐存档域，再喂一次区块加载事件。
    let mut r = Site::open(Some(&mut store));
    r.world = s.world;
    r.now = s.now;
    r.state.align(s.now, &mut store).unwrap();
    let events = [WorldEvent::ChunkLoaded(ChunkPos::new(0, 0, 0))];
    r.state.on_events(&r.world, &events, &mut r.chests);
    assert_eq!(r.summary()[6], before[6], "冷却液不会被扣第二次");
    assert_eq!(r.state.thermal.snapshot().0[0].loaded, 1);
    // 发电机燃料读档后重加（与单机重开试验一致）；再跑 20 秒：批在第 14 秒交付，热锭 2 块经管进冷却器
    // 冷却成 2 块铁锭（各 5 秒），炉渣 1 块进冷却器入料库存，管内无货，冷却液只扣过一批的 10 毫升。
    for d in [[0, 0, 3], [7, 0, 2]] {
        r.state.industry.add_fuel(at(d), "coal", 64);
    }
    r.run(250, 20);
    assert_eq!(r.summary(), [1, 0, 0, 2, 0, 1, 90, 0]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_input_port_takes_only_mapped_ores_up_to_its_capacity() {
    let mut s = Site::open(None);
    s.build(0);
    // 煤、铁锭没有映射，被口拒收；铁矿、铜矿各收到容量 64 为止。
    assert_eq!((s.stock("coal", 3), s.stock("iron_ingot", 3)), (0, 0));
    assert_eq!(
        (s.stock("iron_ore", 100), s.stock("copper_ore", 10)),
        (64, 10)
    );
    assert_eq!(s.count([0, 0, -1], false, "coal"), 0);
}
