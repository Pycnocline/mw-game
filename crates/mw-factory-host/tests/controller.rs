//! 控制器接进工厂：沿线缆认箱子、按设置起名和装程序、随时钟搬运、存档与拆除。

use mw_factory_host::FactoryState;
use mw_logistics::Stack;
use mw_mod_logistics::site::{ChestAccess, Containers};
use mw_save::{SaveError, StateStore};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};
use std::collections::BTreeMap;

const BRAIN: BlockPos = BlockPos::new(3, 4, 3);
const CABLE: BlockPos = BlockPos::new(4, 4, 3);
const SOURCE: BlockPos = BlockPos::new(3, 4, 4);
const TARGET: BlockPos = BlockPos::new(5, 4, 3);
const PROGRAM: &str =
    "ctl:program:every(1, function()\n  move(\"原料\", \"料仓\", { batch = 5 })\nend)\n";

#[derive(Default)]
struct Mem(BTreeMap<String, Vec<u8>>);

impl StateStore for Mem {
    fn read_state(&mut self, domain: &str) -> Result<Option<Vec<u8>>, SaveError> {
        Ok(self.0.get(domain).cloned())
    }
    fn write_state(&mut self, domain: &str, bytes: &[u8]) -> Result<(), SaveError> {
        self.0.insert(domain.to_owned(), bytes.to_vec());
        Ok(())
    }
}

struct Site {
    reg: Registry,
    world: World,
    chests: Containers,
    state: FactoryState,
}

impl Site {
    fn new() -> Self {
        let mut reg = Registry::new();
        mw_machine::register_machine_blocks(&mut reg).unwrap();
        mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
        mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
        for name in mw_mod_structure::KILN_BLOCKS {
            reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
        }
        let (items, recipes) = mw_content::default_items().unwrap();
        let state = FactoryState::open(&reg, items, &recipes, 1, None)
            .unwrap()
            .0;
        let mut world = World::new();
        world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
        let chests = Containers::new(&reg, 64);
        let mut site = Self {
            reg,
            world,
            chests,
            state,
        };
        for (pos, name) in [
            (BRAIN, "base:controller"),
            (CABLE, "base:control_cable"),
            (SOURCE, "base:chest_t1"),
            (TARGET, "base:chest_t1"),
        ] {
            site.set(pos, name);
        }
        site
    }

    fn set(&mut self, pos: BlockPos, name: &str) -> Vec<mw_machine::Dropped> {
        let id = self.reg.lookup(name).unwrap();
        self.world.set_block(pos, id);
        self.frame()
    }

    fn frame(&mut self) -> Vec<mw_machine::Dropped> {
        let events = self.world.drain_events();
        self.state.on_events(&self.world, &events, &mut self.chests)
    }

    fn run(&mut self, ms: u64) {
        self.state.advance(ms).unwrap();
        self.frame();
    }

    fn count(&mut self, pos: BlockPos) -> u32 {
        let (_, store) = self.chests.chest_endpoint(&self.world, pos).unwrap();
        let held = store.read().unwrap().held(0);
        held.unwrap()
    }

    fn fill(&mut self, pos: BlockPos, count: u32) {
        let (_, store) = self.chests.chest_endpoint(&self.world, pos).unwrap();
        store.write().unwrap().give(Stack { item: 0, count });
    }

    fn configure(&mut self, spec: &str) {
        self.state.industry.configure(BRAIN, spec).unwrap();
    }
}

fn programmed() -> Site {
    let mut site = Site::new();
    site.fill(SOURCE, 20);
    site.configure(PROGRAM);
    site.configure("ctl:name:3,4,4:原料");
    site.configure("ctl:name:5,4,3:料仓");
    site
}

#[test]
fn a_program_moves_items_between_named_chests_on_the_factory_clock() {
    let mut site = programmed();
    site.run(500);
    assert_eq!(site.count(TARGET), 0);
    site.run(500);
    assert_eq!((site.count(SOURCE), site.count(TARGET)), (15, 5));
    site.run(2_000);
    assert_eq!((site.count(SOURCE), site.count(TARGET)), (5, 15));
    let echo = site.state.industry.config_of(BRAIN);
    assert_eq!(echo[0], PROGRAM);
    assert!(echo.contains(&"ctl:at:3,4,4:原料".to_owned()), "{echo:?}");
}

#[test]
fn cutting_the_cable_cuts_the_link() {
    let mut site = programmed();
    site.world.set_block(CABLE, AIR);
    site.run(3_000);
    assert_eq!(site.count(TARGET), 0);
}

#[test]
fn the_controller_survives_saving_and_goes_away_with_its_block() {
    let site = programmed();
    let mut mem = Mem::default();
    site.state.industry.save_transit(&mut mem).unwrap();
    let mut other = programmed();
    other.configure("ctl:name:3,4,4:");
    other.state.industry.load_transit(&mut mem).unwrap();
    assert_eq!(
        other.state.industry.config_of(BRAIN)[0],
        site.state.industry.config_of(BRAIN)[0]
    );
    other.run(1_000);
    assert_eq!(other.count(TARGET), 5);
    other.world.set_block(BRAIN, AIR);
    other.frame();
    assert!(!other.state.industry.configurable(BRAIN, PROGRAM));
    assert!(!site.state.industry.configurable(TARGET, PROGRAM));
}
