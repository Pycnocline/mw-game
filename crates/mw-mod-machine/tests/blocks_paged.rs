//! 按代提交的存储里，加工与供电状态按页写出，读档后与写出前一致（#1240）。
use mw_machine::{register_machine_blocks, ItemIo, Machine};
use mw_mod_machine::Workshop;
use mw_runtime::{StateStore, StoreError};
use mw_world::{BlockPos, BlockRegistry, Chunk, Registry, World, AIR};
use std::collections::BTreeMap;

#[derive(Default)]
struct Gens {
    data: BTreeMap<String, Vec<u8>>,
    writes: Vec<String>,
}

impl StateStore for Gens {
    fn read_state(&mut self, d: &str) -> Result<Option<Vec<u8>>, StoreError> {
        Ok(self.data.get(d).cloned())
    }
    fn write_state(&mut self, d: &str, b: &[u8]) -> Result<(), StoreError> {
        self.writes.push(d.into());
        self.data.insert(d.into(), b.to_vec());
        Ok(())
    }
    fn remove_state(&mut self, d: &str) -> Result<(), StoreError> {
        self.data.remove(d);
        Ok(())
    }
    fn immutable_generations(&self) -> bool {
        true
    }
}

/// 两台相距很远的粉碎机，落在不同的页里。
const PLACES: [BlockPos; 2] = [BlockPos::new(1, 0, 0), BlockPos::new(1001, 0, 0)];

fn setup(load: Option<&mut Gens>) -> Workshop {
    let mut blocks = Registry::new();
    register_machine_blocks(&mut blocks).unwrap();
    let mut shop = Workshop::new(&blocks).unwrap();
    let mut world = World::new();
    for p in PLACES {
        world.insert_chunk(p.chunk(), Chunk::filled(AIR));
    }
    world.drain_events();
    if let Some(store) = load {
        assert!(shop.load_blocks(store).is_empty());
    }
    for p in PLACES {
        world.set_block(p, blocks.lookup("base:crusher").unwrap());
    }
    let events = world.drain_events();
    shop.factory.on_events(&world, &events);
    shop
}

#[test]
fn machine_pages_rewrite_alone_and_reload_exactly() {
    let mut shop = setup(None);
    let ore = shop.items().id("copper_ore").unwrap().0;
    let mut store = Gens::default();
    assert!(shop.save_blocks(&mut store).is_empty());
    let pages = |s: &Gens| {
        s.writes
            .iter()
            .filter(|d| d.starts_with("pg--machines--"))
            .count()
    };
    assert_eq!(pages(&store), 2);
    store.writes.clear();
    assert!(shop.save_blocks(&mut store).is_empty());
    assert_eq!(pages(&store), 0);
    assert_eq!(shop.with_machine(PLACES[1], |m| m.insert(ore, 3)), Some(3));
    assert!(shop.save_blocks(&mut store).is_empty());
    assert_eq!(pages(&store), 1);
    let states = |s: &Workshop| PLACES.map(|p| s.read_machine(p, Machine::capture).unwrap());
    let want = states(&shop);
    let mut loaded = setup(Some(&mut store));
    assert_eq!(states(&loaded), want);
    store.writes.clear();
    assert!(loaded.save_blocks(&mut store).is_empty());
    assert_eq!(pages(&store), 0);
}
