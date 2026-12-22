//! 车间频率读数与出力优先级调节器：缺电看得出来，调节器改得动贴着的设备，读档后仍在。

use mw_factory_host::{FactoryState, PowerClass};
use mw_mod_logistics::site::Containers;
use mw_save::DirStore;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

const GENERATOR: BlockPos = BlockPos::new(0, 1, 1);
const METER: BlockPos = BlockPos::new(2, 1, 1);
const CRUSHER: BlockPos = BlockPos::new(4, 1, 1);
const BY_SOURCE: BlockPos = BlockPos::new(0, 2, 1);
const BY_CRUSHER: BlockPos = BlockPos::new(4, 2, 1);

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
        world.drain_events();
        let chests = Containers::new(&reg, 64);
        Self {
            reg,
            world,
            state,
            chests,
        }
    }

    fn set(&mut self, pos: BlockPos, name: &str) {
        let id = self.reg.lookup(&format!("base:{name}")).unwrap();
        self.world.set_block(pos, id);
    }

    fn flush(&mut self) {
        let events = self.world.drain_events();
        self.state.on_events(&self.world, &events, &mut self.chests);
    }

    /// 没加燃料的发电机带一台有料的粉碎机，两个调节器各贴一头。
    fn lay(&mut self) {
        self.set(GENERATOR, "generator");
        self.set(BlockPos::new(1, 1, 1), "cable");
        self.set(METER, "grid_meter");
        self.set(BlockPos::new(3, 1, 1), "cable");
        self.set(CRUSHER, "crusher");
        self.set(BY_SOURCE, "charge_priority_controller");
        self.set(BY_CRUSHER, "charge_priority_controller");
    }

    fn class(&self) -> PowerClass {
        let factory = &self.state.industry.shop.factory;
        let id = factory.machines.machine_at(CRUSHER).unwrap();
        factory.plant.machine(id).power_turn().class
    }

    fn source_priority(&self) -> u8 {
        self.state.industry.shop.factory.plant.grid().spec().sources[0].priority
    }

    fn click(&mut self, pos: BlockPos, times: usize) {
        for _ in 0..times {
            assert!(self.state.industry.use_block(pos));
        }
    }
}

#[test]
fn the_controller_drives_its_neighbours_and_reverts_when_broken() {
    let mut s = Site::open(None);
    s.lay();
    s.flush();
    let default = s.source_priority();
    s.click(BY_CRUSHER, 1);
    assert_eq!(
        s.state.industry.take_notice(),
        Some("play.factory.priority.s1")
    );
    assert_eq!(s.class(), PowerClass::Protected);
    s.click(BY_CRUSHER, 2);
    assert_eq!(s.class(), PowerClass::Background);
    s.click(BY_CRUSHER, 1);
    assert_eq!(s.class(), PowerClass::Normal);

    let other = if default == 1 { 3 } else { 1 };
    s.click(BY_SOURCE, usize::from(other));
    assert_eq!(s.source_priority(), other);
    s.click(BY_CRUSHER, 3);
    s.set(BY_SOURCE, "cable");
    s.world.set_block(BY_CRUSHER, AIR);
    s.flush();
    assert_eq!(s.source_priority(), default);
    assert_eq!(s.class(), PowerClass::Normal);
}

#[test]
fn a_setting_reaches_devices_placed_later_and_survives_a_reload() {
    let mut s = Site::open(None);
    s.set(BY_SOURCE, "charge_priority_controller");
    s.set(BY_CRUSHER, "charge_priority_controller");
    s.flush();
    s.click(BY_SOURCE, 1);
    s.click(BY_CRUSHER, 3);
    s.lay();
    s.flush();
    assert_eq!(s.source_priority(), 1);
    assert_eq!(s.class(), PowerClass::Background);

    let dir = std::env::temp_dir().join(format!("mw-priority-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut store = DirStore::create(&dir, &s.reg, Default::default()).unwrap();
    assert!(s.state.save_domains(&mut store).is_empty());
    let mut again = Site::open(Some(&mut store));
    again.lay();
    again.flush();
    assert_eq!(again.source_priority(), 1);
    assert_eq!(again.class(), PowerClass::Background);
    let power = &again.state.industry.shop.factory.power;
    assert_eq!(power.controller_setting(BY_CRUSHER), 3);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_meter_shows_the_frequency_falling_when_power_is_short() {
    let mut s = Site::open(None);
    s.lay();
    s.flush();
    let ore = s.state.industry.items().id("iron_ore").unwrap().0;
    s.state
        .industry
        .with_machine(CRUSHER, |m| m.input.insert(ore, 20));
    s.state.advance(2_000).unwrap();
    let window = s.state.machine_window(METER, 0).unwrap();
    let health = window.meter.unwrap().health;
    assert!(health.demand > 0);
    assert_eq!(health.short, health.demand);
    assert_eq!(health.frequency(), 4800);
    assert_eq!(health.shed, Some(PowerClass::Normal));
    let back = mw_factory_host::MachineWindow::decode(&window.encode()).unwrap();
    assert_eq!(back, window);

    s.state.industry.add_fuel(GENERATOR, "coal", 20);
    s.state.advance(2_000).unwrap();
    let health = s
        .state
        .machine_window(METER, 0)
        .unwrap()
        .meter
        .unwrap()
        .health;
    assert!(health.demand > 0);
    assert_eq!((health.short, health.frequency()), (0, 5000));
}

#[test]
fn changing_a_priority_keeps_the_meter_reading() {
    let mut s = Site::open(None);
    s.lay();
    s.flush();
    let ore = s.state.industry.items().id("iron_ore").unwrap().0;
    s.state
        .industry
        .with_machine(CRUSHER, |m| m.input.insert(ore, 20));
    s.state.industry.add_fuel(GENERATOR, "coal", 20);
    s.state.advance(2_000).unwrap();
    let power = |s: &Site| {
        s.state
            .machine_window(METER, 0)
            .unwrap()
            .meter
            .unwrap()
            .power
    };
    let before = power(&s);
    assert!(before > 0);
    s.click(BY_SOURCE, 1);
    s.state.advance(2_000).unwrap();
    assert_eq!(power(&s), before);
    s.world.set_block(BY_SOURCE, AIR);
    s.flush();
    s.state.advance(2_000).unwrap();
    assert_eq!(power(&s), before);
}

#[test]
fn a_chunk_holding_only_a_controller_belongs_to_the_factory() {
    let s = Site::open(None);
    let block = s.reg.lookup("base:charge_priority_controller").unwrap();
    let mut chunk = Chunk::filled(AIR);
    assert!(!s.state.chunk_has_factory(&chunk, &|_| false));
    chunk.set(mw_world::LocalPos { x: 0, y: 0, z: 0 }, block);
    assert!(s.state.chunk_has_factory(&chunk, &|_| false));
}
