//! 晶圆厂房端到端（单机与服务端共用 `FactoryState`）：围合成形、净化到开工线、
//! 硅棒与蒸馏水从进料口进，切出的晶圆留在厂内接着做成芯片，芯片从出料口出，存档读回后厂房仍在。

use mw_factory_host::FactoryState;
use mw_mod_logistics::site::Containers;
use mw_save::DirStore;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

const TERMINAL: BlockPos = BlockPos::new(5, 3, 5);
const IN: BlockPos = BlockPos::new(1, 2, 3);
const WATER: BlockPos = BlockPos::new(1, 2, 5);
const OUT: BlockPos = BlockPos::new(9, 2, 3);
const ENERGY: BlockPos = BlockPos::new(9, 2, 5);
const CABLE: BlockPos = BlockPos::new(10, 2, 5);
const SOURCE: BlockPos = BlockPos::new(11, 2, 5);

/// 各种外壳混着用也算同一间厂房。
const WALLS: [&str; 6] = [
    "cleanroom_panel",
    "plant_wall",
    "plant_roof",
    "plant_window_band",
    "plant_column",
    "plant_truss",
];

struct Hall {
    reg: Registry,
    world: World,
    state: FactoryState,
    chests: Containers,
    now: u64,
}

impl Hall {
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

    fn put(&mut self, at: BlockPos, name: &str) {
        let id = self.reg.lookup(&format!("base:{name}")).unwrap();
        self.world.set_block(at, id);
    }

    fn flush(&mut self) {
        let events = self.world.drain_events();
        let back = self.state.on_events(&self.world, &events, &mut self.chests);
        assert!(back.is_empty(), "{back:?}");
    }

    /// 内部 x 2..=8、y 2..=4、z 2..=6，共 105 格。
    fn build(&mut self) {
        for x in 1..=9 {
            for y in 1..=5 {
                for z in 1..=7 {
                    if x == 1 || x == 9 || y == 1 || y == 5 || z == 1 || z == 7 {
                        let wall = WALLS[(x + y + z) as usize % WALLS.len()];
                        self.put(BlockPos::new(x, y, z), wall);
                    }
                }
            }
        }
        self.put(BlockPos::new(5, 5, 4), "plant_filter_t3");
        self.put(IN, "port_item_in");
        self.put(WATER, "port_fluid_in_t1");
        self.put(OUT, "port_item_out");
        self.put(ENERGY, "port_energy_t3");
        self.put(CABLE, "cable_t3");
        self.put(SOURCE, "creative_source");
        self.put(TERMINAL, "plant_terminal_wafer");
        self.put(BlockPos::new(3, 2, 3), "wafer_stepper_t3");
        self.put(BlockPos::new(4, 2, 3), "wafer_saw_t3");
        self.flush();
    }

    fn item(&self, key: &str) -> u32 {
        self.state.industry.items().id(key).unwrap().0
    }

    fn run(&mut self, ms: u64) {
        for _ in 0..ms / 50 {
            self.flush();
            self.state.advance(50).unwrap();
            self.now += 50;
        }
    }

    fn output(&self, key: &str) -> u32 {
        let id = self.item(key);
        let read = |m: &mw_machine::Machine| m.output.count(id);
        self.state.industry.read_machine(OUT, read).unwrap()
    }
}

#[test]
fn hall_purifies_then_makes_chips_and_survives_reload() {
    let mut hall = Hall::open(None);
    hall.build();
    // 成形检测按游戏时间推进，过一刻后出入口才开容量。
    hall.run(100);
    let rod = hall.item("rod_silicon");
    let water = hall
        .state
        .industry
        .shop
        .fluid_id("distilled_water")
        .unwrap();
    let wafer = hall.item("wafer_g2");
    let put = |m: &mut mw_machine::Machine| m.input.insert(rod, 2) + m.input.insert(wafer, 2);
    assert_eq!(hall.state.industry.with_machine(IN, put), Some(4));
    let fill = |m: &mut mw_machine::Machine| m.tanks_in[0].write().unwrap().fill(water, 400);
    assert_eq!(hall.state.industry.with_machine(WATER, fill), Some(Ok(400)));

    hall.run(1_000);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert!(view.formed && view.missing.is_empty(), "{view:?}");
    assert_eq!((view.devices, view.required), (2, 90));
    assert_eq!(hall.state.plant_at(BlockPos::new(3, 2, 3)), Some(TERMINAL));
    assert_eq!(hall.state.plant_at(CABLE), None);

    // 风量 500、105 格：每秒 4 点（上限），约 25 秒到 100。
    hall.run(80_000);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert_eq!(view.cleanliness, 100, "{view:?}");
    // 两根硅棒切成两片晶圆，留在厂内；连同放进去的两片共四片，各出 6 到 8 颗。
    assert!(hall.output("chip_g2") >= 24, "{view:?}");
    assert_eq!(hall.output("wafer_g2"), 0, "{view:?}");
    // 硅棒和晶圆都用完了，页面要说清缺哪样：按设备顺序先报切片机的硅棒。
    let short = hall.state.plant_short(&view);
    assert_eq!(short, Some(("rod_silicon".to_owned(), false)), "{view:?}");

    let dir = std::env::temp_dir().join(format!("mw-plant-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut store = DirStore::create(&dir, &hall.reg, Default::default()).unwrap();
    assert!(hall.state.save_domains(&mut store).is_empty());
    let mut back = Hall::open(Some(&mut store));
    back.state.align(hall.now, &mut store).unwrap();
    back.world = hall.world;
    let at = [TERMINAL];
    let events: Vec<_> = at
        .iter()
        .map(|&pos| mw_world::WorldEvent::BlockChanged {
            pos,
            old: AIR,
            new: back.world.block_or_air(pos),
        })
        .collect();
    back.state.on_events(&back.world, &events, &mut back.chests);
    let view = back.state.plant_view(TERMINAL).unwrap();
    assert!(view.formed && !view.checking, "{view:?}");
    let _ = std::fs::remove_dir_all(&dir);
}
