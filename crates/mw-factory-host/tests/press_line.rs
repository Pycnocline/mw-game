//! 压板线（单机与服务端共用 `FactoryState`）：排成线整批压，拆掉一台就回到一次一份。

use mw_factory_host::FactoryState;
use mw_machine::press_line::LINE_RUNS;
use mw_mod_logistics::site::Containers;
use mw_mod_plant::Module;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

const PRESS: BlockPos = BlockPos::new(6, 4, 4);

struct Site {
    reg: Registry,
    world: World,
    state: FactoryState,
    chests: Containers,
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
        mw_content::whole_machines::register_blocks(&mut reg).unwrap();
        let (items, recipes) = mw_content::default_items().unwrap();
        let (state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
        let mut world = World::new();
        for x in -3..=5 {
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

    /// 主格离主机架 `x` 格。
    fn put(&mut self, x: i32, name: &str) {
        let id = self.reg.lookup(&format!("base:{name}")).unwrap();
        self.world.set_block(PRESS.offset([x, 0, 0]), id);
        self.flush();
    }

    fn cut(&mut self, x: i32) {
        self.world.set_block(PRESS.offset([x, 0, 0]), AIR);
        self.flush();
    }

    fn formed(&self) -> bool {
        self.state.press_lines.line(PRESS).is_some()
    }

    fn flush(&mut self) {
        let events = self.world.drain_events();
        self.state.on_events(&self.world, &events, &mut self.chests);
    }

    /// 机器此刻一批最多压几份。
    fn bulk(&self) -> u32 {
        let read = |m: &mw_machine::Machine| m.bulk();
        self.state.industry.read_machine(PRESS, read).unwrap()
    }
}

#[test]
fn the_batch_grows_with_every_stand_and_falls_back_when_a_part_goes() {
    let mut s = Site::new();
    s.put(0, "press_t5");
    assert_eq!(s.bulk(), 1);
    s.put(-13, "mill_furnace");
    s.put(9, "mill_cooling");
    assert_eq!((s.bulk(), s.formed()), (1, false));
    s.put(24, "mill_coiler");
    assert_eq!((s.bulk(), s.formed()), (LINE_RUNS[0], true));
    // 拆掉后半截，加机架，再把冷却段和卷取机接到外侧。
    for (stands, end) in [(2, 6), (3, 12)] {
        s.cut(end + 3);
        s.cut(end + 18);
        assert_eq!(s.bulk(), 1);
        s.put(end, "mill_stand");
        s.put(end + 9, "mill_cooling");
        s.put(end + 24, "mill_coiler");
        assert_eq!(s.bulk(), LINE_RUNS[stands - 1]);
    }
    s.cut(-13);
    assert_eq!((s.bulk(), s.formed()), (1, false));
}

/// 成线后别的件的每一格都是主机架，散了就不是了。
#[test]
fn every_cell_of_a_line_leads_to_the_main_stand() {
    let mut s = Site::new();
    s.put(0, "press_t5");
    s.put(-13, "mill_furnace");
    s.put(9, "mill_cooling");
    // 卷取机的主格，和它最靠外、离地两格的走道。
    let coiler = [24, 0, 0];
    let deck = [32, 1, 1];
    let found = |s: &Site, off| s.state.industry.is_machine(PRESS.offset(off));
    assert!(!found(&s, coiler));
    s.put(24, "mill_coiler");
    let machines = &s.state.industry.shop.factory.machines;
    for off in [coiler, deck, [-13, 0, 0], [-23, 1, 0]] {
        assert_eq!(machines.home(PRESS.offset(off)), PRESS, "{off:?}");
        assert!(found(&s, off), "{off:?}");
    }
    s.cut(9);
    assert!(!found(&s, coiler) && !found(&s, deck));
    assert!(found(&s, [0, 0, 0]));
}

/// 每件点开是自己的页面，说得出整条线缺什么；主机架开的还是机器窗口。
#[test]
fn every_piece_has_its_own_page_and_the_line_waits_for_its_cabinets() {
    let mut s = Site::new();
    s.put(0, "press_t5");
    s.put(-13, "mill_furnace");
    s.put(6, "mill_stand");
    s.put(15, "mill_cooling");
    let coiler = PRESS.offset([30, 0, 0]);
    let furnace = PRESS.offset([-13, 0, 0]);
    let lacking = |s: &Site| s.state.plant_piece(furnace).unwrap().lacking;
    assert!(lacking(&s).contains(&Module::Stage("mill_coiler")));
    s.put(30, "mill_coiler");
    assert_eq!(lacking(&s), [Module::Control, Module::Power].into());
    let window = |s: &Site, at| s.state.machine_window(at, 0);
    assert_eq!(window(&s, PRESS).unwrap().reason, 23);
    for (x, name) in [(-14, "plant_control"), (-11, "plant_power")] {
        let id = s.reg.lookup(&format!("base:{name}")).unwrap();
        s.world.set_block(PRESS.offset([x, 0, -1]), id);
    }
    s.flush();
    assert!(lacking(&s).is_empty() && s.formed());
    assert!(![23, 24, 28].contains(&window(&s, PRESS).unwrap().reason));
    for (at, name) in [
        (furnace, "mill_furnace"),
        (PRESS.offset([6, 0, 0]), "mill_stand"),
        (coiler, "mill_coiler"),
    ] {
        assert!(window(&s, at).is_none(), "{name} 不开主机架的窗口");
        let page = s.state.plant_piece(at).unwrap();
        assert_eq!((page.module, page.stations), (Some(Module::Stage(name)), 1));
        assert!(mw_factory_host::is_plant_piece(name));
    }
}

#[test]
fn the_line_is_kept_in_the_save_and_bad_bytes_are_refused() {
    let mut s = Site::new();
    for (x, name) in [
        (0, "press_t5"),
        (-13, "mill_furnace"),
        (9, "mill_cooling"),
        (24, "mill_coiler"),
    ] {
        s.put(x, name);
    }
    let line = *s.state.press_lines.line(PRESS).unwrap();
    let bytes = s.state.press_lines.save();
    let mut back = mw_mod_machine::PressLineSite::new(&s.reg);
    back.load(&bytes).unwrap();
    assert_eq!(back.line(PRESS), Some(&line));
    let mut bad = bytes.clone();
    *bad.last_mut().unwrap() = 9;
    assert!(back.load(&bad).is_err());
    assert!(back.load(&bytes[..bytes.len() - 1]).is_err());
    assert_eq!(back.line(PRESS), Some(&line), "读坏的内容不改原状态");
}
