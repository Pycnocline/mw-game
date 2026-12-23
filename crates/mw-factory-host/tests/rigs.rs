//! 不进厂房的大机器：每个工位单独一台，旁边有控制柜和配电柜才开工，说得清缺哪样，存档记住。

use mw_factory_host::FactoryState;
use mw_machine::Diagnosis;
use mw_mod_logistics::site::Containers;
use mw_mod_machine::RigSite;
use mw_mod_plant::{Module, STATIONS_PER_MODULE};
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
        let (items, recipes) = mw_content::default_items().unwrap();
        let (state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
        let mut world = World::new();
        for x in 0..=3 {
            world.insert_chunk(ChunkPos::new(x, 0, 0), Chunk::filled(AIR));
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
fn an_empty_table_of_kinds_is_harmless() {
    let s = Site::new();
    let site = RigSite::new(&s.reg, &[]);
    assert!(site.rig(CONTROL).is_none());
}
