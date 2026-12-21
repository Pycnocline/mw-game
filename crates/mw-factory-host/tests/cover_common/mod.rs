//! 面件测试共用的现场与设置文本。
#![allow(dead_code)]

use mw_factory_host::FactoryState;
use mw_logistics::store::ItemStore;
use mw_logistics::Stack;
use mw_mod_factory::CoverWant;
use mw_mod_logistics::site::Containers;
use mw_save::{SaveError, StateStore};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};
use std::collections::BTreeMap;

pub const CRUSHER: BlockPos = BlockPos::new(2, 4, 8);
pub const CHEST: BlockPos = BlockPos::new(3, 4, 8);

pub fn cover_item(face: u8, pull: bool, tier: u8, keys: &[&str]) -> String {
    let keys = keys.to_vec();
    mw_mod_factory::cover_item(face, Some(&CoverWant::Push { pull, tier, keys }))
}

pub fn cover_off_item(face: u8) -> String {
    mw_mod_factory::cover_item(face, None)
}

pub fn cover_meter_item(face: u8, pull: bool, mode: &str, n: u32, key: &str) -> String {
    let want = CoverWant::Meter { pull, mode, n, key };
    mw_mod_factory::cover_item(face, Some(&want))
}

pub fn cover_pump_item(face: u8, pull: bool, tier: u8) -> String {
    mw_mod_factory::cover_item(face, Some(&CoverWant::Pump { pull, tier }))
}

#[derive(Default)]
pub struct Mem(BTreeMap<String, Vec<u8>>);

impl StateStore for Mem {
    fn read_state(&mut self, domain: &str) -> Result<Option<Vec<u8>>, SaveError> {
        Ok(self.0.get(domain).cloned())
    }
    fn write_state(&mut self, domain: &str, bytes: &[u8]) -> Result<(), SaveError> {
        self.0.insert(domain.to_owned(), bytes.to_vec());
        Ok(())
    }
}

pub fn registry() -> Registry {
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
    mw_content::shard_blocks::register_glow_twins(&mut reg).unwrap();
    mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
    for name in mw_mod_structure::KILN_BLOCKS {
        reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
    }
    reg
}

pub struct Site {
    pub reg: Registry,
    pub world: World,
    pub state: FactoryState,
    pub chests: Containers,
}

impl Site {
    pub fn open() -> Self {
        let reg = registry();
        let (items, recipes) = mw_content::default_items().unwrap();
        let (state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
        let mut world = World::new();
        world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
        world.drain_events();
        let chests = Containers::new(&reg, 64);
        let mut s = Self {
            reg,
            world,
            state,
            chests,
        };
        for (p, name) in [(CRUSHER, "crusher"), (CHEST, "chest")] {
            let id = s.reg.lookup(&format!("base:{name}")).unwrap();
            s.world.set_block(p, id);
        }
        s.feed();
        let ore = s.id("copper_ore");
        let coal = s.id("coal");
        let chest = s.chests.chest_at(&s.world, CHEST).unwrap();
        let mut c = chest.write().unwrap();
        assert_eq!(
            c.give(Stack {
                item: ore,
                count: 12
            }),
            12
        );
        assert_eq!(
            c.give(Stack {
                item: coal,
                count: 6
            }),
            6
        );
        drop(c);
        s
    }

    pub fn id(&self, key: &str) -> u32 {
        self.state.industry.items().id(key).unwrap().0
    }

    pub fn feed(&mut self) {
        let events = self.world.drain_events();
        let lost = self.state.on_events(&self.world, &events, &mut self.chests);
        assert!(lost.is_empty());
    }

    pub fn run(&mut self, steps: &[u64], total_ms: u64) {
        let (mut done, mut i) = (0, 0);
        while done < total_ms {
            let dt = steps[i % steps.len()].min(total_ms - done);
            self.state.advance(dt).unwrap();
            self.feed();
            done += dt;
            i += 1;
        }
    }

    /// 粉碎机输入里的铜矿与煤，箱子里的铜矿与煤。
    pub fn counts(&mut self) -> [u32; 4] {
        let (ore, coal) = (self.id("copper_ore"), self.id("coal"));
        let (a, b) = self
            .state
            .industry
            .with_machine(CRUSHER, |m| (m.input.count(ore), m.input.count(coal)))
            .unwrap();
        let chest = self.chests.chest_at(&self.world, CHEST).unwrap();
        let c = chest.read().unwrap();
        [a, b, c.count_of(ore), c.count_of(coal)]
    }
}
