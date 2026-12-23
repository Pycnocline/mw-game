//! 不进厂房的大机器：每个工位单独一台，旁边有控制柜和配电柜才开工，说得清缺哪样，存档记住。

use mw_factory_host::FactoryState;
use mw_machine::Diagnosis;
use mw_mod_logistics::site::Containers;
use mw_mod_machine::RigSite;
use mw_mod_plant::{Module, Span, STATIONS_PER_MODULE};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, WorldEvent, AIR};

/// 工位主格离地一格；工位 6×6×6，背面在 z 方向第 6 格。
const Y: i32 = 4;
const CONTROL: BlockPos = BlockPos::new(3, Y, 10);
const POWER: BlockPos = BlockPos::new(6, Y, 10);

struct Site {
    reg: Registry,
    world: World,
    state: FactoryState,
    chests: Containers,
}

/// 第 `n` 个工位的主格，一个挨一个往东排。
fn cell(n: usize) -> BlockPos {
    BlockPos::new(3 + 6 * n as i32, Y, 4)
}

impl Site {
    fn new() -> Self {
        let mut reg = Registry::new();
        mw_worldgen::palette::Palette::register(&mut reg).unwrap();
        mw_machine::register_machine_blocks(&mut reg).unwrap();
        mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
        mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
        for name in mw_mod_structure::KILN_BLOCKS {
            reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
        }
        let endgame = mw_content::shard_items::ENDGAME_GROUPS;
        mw_content::shard_extra::register_extra_blocks(&mut reg, endgame).unwrap();
        let (items, recipes) = mw_content::default_items().unwrap();
        let (state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
        let mut world = World::new();
        for x in 0..=3 {
            for z in 0..2 {
                world.insert_chunk(ChunkPos::new(x, 0, z), Chunk::filled(AIR));
            }
        }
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
        self.flush();
    }

    fn cut(&mut self, pos: BlockPos) {
        self.world.set_block(pos, AIR);
        self.flush();
    }

    fn flush(&mut self) {
        let events = self.world.drain_events();
        self.state.on_events(&self.world, &events, &mut self.chests);
    }

    fn waits(&self, n: usize) -> bool {
        self.state.industry.shop.diagnose(cell(n)) == Some(Diagnosis::Unserved)
    }

    /// 机器窗口里的停工原因编码。
    fn reason(&self, n: usize) -> u8 {
        self.state.machine_window(cell(n), 0).unwrap().reason
    }
}

#[test]
fn a_station_waits_for_both_cabinets_and_names_the_missing_one() {
    let mut s = Site::new();
    s.put(cell(0), "assembler_t5");
    assert!(s.waits(0));
    assert_eq!(s.reason(0), 23);
    s.put(CONTROL, "plant_control:south");
    assert!(s.waits(0));
    assert_eq!(s.reason(0), 24);
    s.put(cell(1), "assembler_t6");
    s.put(POWER, "plant_power:south");
    assert!(!s.waits(0) && !s.waits(1));
    let view = s.state.plant_piece(CONTROL).unwrap();
    assert_eq!((view.stations, view.on), (2, Some(true)));
    assert!(view.lacking.is_empty());
    s.cut(POWER);
    assert!(s.waits(0) && s.waits(1));
}

#[test]
fn the_fifth_station_needs_a_second_set() {
    let mut s = Site::new();
    s.put(CONTROL, "plant_control:south");
    s.put(POWER, "plant_power:south");
    for n in 0..=STATIONS_PER_MODULE {
        s.put(cell(n), "assembler_t5");
    }
    assert!((0..STATIONS_PER_MODULE).all(|n| !s.waits(n)));
    assert!(s.waits(STATIONS_PER_MODULE));
    let view = s.state.plant_piece(CONTROL).unwrap();
    assert_eq!(view.lacking, [Module::Control, Module::Power].into());
}

#[test]
fn small_machines_need_no_cabinets() {
    let mut s = Site::new();
    s.put(cell(0), "assembler_t4");
    assert!(!s.waits(0));
}

#[test]
fn the_switch_and_the_group_survive_saving_before_the_chunk_returns() {
    let mut s = Site::new();
    s.put(cell(0), "assembler_t5");
    s.put(CONTROL, "plant_control:south");
    s.put(POWER, "plant_power:south");
    assert!(s.state.set_plant_switch(CONTROL, false));
    assert!(s.waits(0));
    assert_eq!(s.reason(0), 26);

    let bytes = s.state.rigs.save();
    let shop = &mut s.state.industry.shop;
    shop.factory
        .plant
        .machine_mut(shop.factory.machines.machine_at(cell(0)).unwrap())
        .set_unserved(false);
    s.state.rigs.load(&mut shop.factory, &bytes).unwrap();
    assert!(s.waits(0), "读档后不用等区块载入");
    assert_eq!(s.state.rigs.switch(CONTROL), Some(false));
    let cut = &bytes[..bytes.len() - 1];
    assert!(s
        .state
        .rigs
        .load(&mut s.state.industry.shop.factory, cut)
        .is_err());
    assert_eq!(s.state.rigs.switch(CONTROL), Some(false));

    assert!(s.state.set_plant_switch(CONTROL, true));
    assert!(!s.waits(0));
    // 区块流出不散组；回来时柜子没了才散。
    let at = CONTROL.chunk();
    s.state
        .on_events(&s.world, &[WorldEvent::ChunkUnloaded(at)], &mut s.chests);
    assert!(!s.waits(0));
    s.world.set_block(CONTROL, AIR);
    s.world.drain_events();
    s.state
        .on_events(&s.world, &[WorldEvent::ChunkLoaded(at)], &mut s.chests);
    assert!(s.waits(0));
}

#[test]
fn a_pouring_station_names_the_section_it_lacks_and_order_is_free() {
    let mut s = Site::new();
    s.put(cell(1), "caster_t5");
    // 浇注站深七格，柜子比装配工位靠后一格。
    let behind = |p: BlockPos| BlockPos::new(p.x + 6, p.y, p.z + 1);
    s.put(behind(CONTROL), "plant_control:south");
    s.put(behind(POWER), "plant_power:south");
    for (n, part) in [(0, "cast_shaker"), (2, "cast_moulder"), (3, "cast_cooler")] {
        assert!(s.waits(1), "还缺 {part}");
        s.put(cell(n), part);
    }
    assert!(!s.waits(1));
    s.cut(cell(3));
    let window = s.state.machine_window(cell(1), 0).unwrap();
    assert_eq!(
        (window.reason, window.reason_item.as_str()),
        (28, "cast_cooler")
    );
    let view = s.state.plant_piece(cell(0)).unwrap();
    assert_eq!(view.module, Some(Module::Stage("cast_shaker")));
    assert_eq!(view.lacking, [Module::Stage("cast_cooler")].into());
}

/// 联机时客户端只凭名字决定要不要开页面，工位自己开的是机器窗口。
#[test]
fn every_section_has_a_page_by_name() {
    for name in [
        "cast_shaker",
        "melt_teemer",
        "scrap_sorter:south",
        "plant_control",
    ] {
        assert!(
            mw_factory_host::is_plant_piece(&format!("base:{name}")),
            "{name}"
        );
    }
    assert!(!mw_factory_host::is_plant_piece("base:caster_t5"));
}

#[test]
fn an_empty_table_of_kinds_is_harmless() {
    let s = Site::new();
    let site = RigSite::new(&s.reg, &[]);
    assert!(site.rig(CONTROL).is_none());
}

/// 每台大机器从西到东的一排：工序段照实际宽度首尾相接，工位排在中间。
#[test]
fn every_machine_runs_once_its_row_is_complete() {
    let rows: [&[&str]; 13] = [
        &["grind_feeder", "crusher_t5", "grind_cyclone"],
        &["lathe_t5", "tool_magazine"],
        &["rod_payoff", "wire_drawer_t5", "rod_spooler"],
        &["strip_uncoiler", "former_t5", "weld_cooler", "weld_saw"],
        &["separator_t5", "slurry_tank"],
        &["scrap_conveyor", "recycler_t5", "scrap_sorter"],
        &["melter_t5", "melt_teemer"],
        &["alloyer_t5", "vacuum_pumps"],
        &["bulk_furnace_t2", "bulk_hopper", "bulk_tap"],
        &["press_pump", "dense_compressor", "seed_loader"],
        &["ring_injector", "star_fuel_synthesizer", "fuel_canner"],
        &["hot_medium_cooler", "coolant_pump"],
        &["mill_furnace", "press_t5", "mill_cooling", "mill_coiler"],
    ];
    for row in rows {
        let mut s = Site::new();
        let mut edge = 0;
        let mut station = None;
        for name in row {
            let id = s.reg.lookup(&format!("base:{name}")).unwrap();
            let span = Span::of(&s.reg, id);
            let home = BlockPos::new(edge - span.min[0], Y, 4);
            s.put(home, name);
            edge = home.x + span.max[0] + 1;
            if s.state.plant_piece(home).is_none() {
                station = Some((home, span));
            }
        }
        let (home, span) = station.unwrap();
        let behind = home.z + span.max[2] + 1;
        let waits = |s: &Site| s.state.industry.shop.diagnose(home) == Some(Diagnosis::Unserved);
        assert!(waits(&s), "{row:?} 还没放柜子");
        s.put(BlockPos::new(home.x - 1, Y, behind), "plant_control:south");
        s.put(BlockPos::new(home.x + 1, Y, behind), "plant_power:south");
        assert!(!waits(&s), "{row:?}：{:?}", s.state.rigs.rig(home));
    }
}

#[test]
fn a_piece_standing_alone_says_where_it_belongs() {
    let s = Site::new();
    let hosts = |block: &str| s.state.lone_piece(cell(0), block);
    // 工序段说它的机器，厂房设备说它的厂房，柜子哪种机器都能用。
    assert_eq!(hosts("base:cast_moulder:east"), Some(vec!["caster_t5"]));
    assert_eq!(hosts("base:mill_stand").unwrap().last(), Some(&"press_t5"));
    assert_eq!(
        hosts("base:works_coke_oven"),
        Some(vec!["plant_terminal_steel"])
    );
    assert_eq!(hosts("base:plant_control"), Some(Vec::new()));
    // 有机器窗口的工位、普通方块不归它管。
    assert_eq!(hosts("base:caster_t5"), None);
    assert_eq!(hosts("base:stone"), None);
}
