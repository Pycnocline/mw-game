#![cfg(feature = "factory")]
//! 储罐和仓库：共享存储、连柱视图、拆掉时不丢，以及随存档保存。

use mw_machine::register_machine_blocks;
use mw_play::{Containers, COLUMN_MAX};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

use mw_save::{SaveError, StateStore};
use std::collections::HashMap;

#[derive(Default)]
struct Mem(HashMap<String, Vec<u8>>);

impl StateStore for Mem {
    fn read_state(&mut self, d: &str) -> Result<Option<Vec<u8>>, SaveError> {
        Ok(self.0.get(d).cloned())
    }
    fn write_state(&mut self, d: &str, b: &[u8]) -> Result<(), SaveError> {
        self.0.insert(d.to_string(), b.to_vec());
        Ok(())
    }
}

const WATER: u32 = 1;
const OIL: u32 = 2;

fn at(y: i32) -> BlockPos {
    BlockPos::new(1, y, 1)
}

fn setup() -> (Registry, World, Containers) {
    let mut reg = Registry::new();
    register_machine_blocks(&mut reg).unwrap();
    let cont = Containers::new(&reg, 64);
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    world.drain_events();
    (reg, world, cont)
}

fn put(reg: &Registry, world: &mut World, y: i32, name: &str) {
    world.set_block(at(y), reg.lookup(name).unwrap());
}

fn fill(cont: &mut Containers, world: &World, y: i32, fluid: u32, ml: u32) {
    let t = cont.tanks().tank_at(world, at(y)).unwrap();
    assert_eq!(t.write().unwrap().fill(fluid, ml).unwrap(), ml);
}

#[test]
fn a_tank_has_its_own_capacity_and_handle() {
    let (reg, mut world, mut cont) = setup();
    put(&reg, &mut world, 1, "base:tank");
    let a = cont.tanks().tank_at(&world, at(1)).unwrap();
    let b = cont.tanks().tank_at(&world, at(1)).unwrap();
    assert_eq!(a.read().unwrap().capacity(), 12_000);
    a.write().unwrap().fill(WATER, 5_000).unwrap();
    assert_eq!(
        b.read().unwrap().contents(),
        Some((WATER, 5_000)),
        "同一份存储"
    );
    assert!(cont.tanks().tank_at(&world, at(2)).is_none());
}

#[test]
fn the_warehouse_holds_seventy_two_slots() {
    let (reg, mut world, mut cont) = setup();
    put(&reg, &mut world, 1, "base:warehouse");
    let w = cont.chest_at(&world, at(1)).unwrap();
    assert_eq!(w.read().unwrap().slots().len(), 72);
}

#[test]
fn stacked_tanks_form_a_column_and_empty_ones_do_not_join_two_fluids() {
    let (reg, mut world, mut cont) = setup();
    for y in 1..=3 {
        put(&reg, &mut world, y, "base:tank");
    }
    fill(&mut cont, &world, 1, WATER, 12_000);
    fill(&mut cont, &world, 3, OIL, 4_000);
    let low = cont.tanks().column_at(&world, at(2));
    assert_eq!(low.len(), 2, "水和空罐一柱，油另起一柱");
    assert_eq!(low[0].contents, Some((WATER, 12_000)));
    let high = cont.tanks().column_at(&world, at(3));
    assert_eq!(high.len(), 1);
    assert_eq!(high[0].contents, Some((OIL, 4_000)));
}

#[test]
fn a_column_stops_at_eight_tanks() {
    let (reg, mut world, mut cont) = setup();
    for y in 1..=9 {
        put(&reg, &mut world, y, "base:tank");
        fill(&mut cont, &world, y, WATER, 12_000);
    }
    assert_eq!(cont.tanks().column_at(&world, at(1)).len(), COLUMN_MAX);
    assert_eq!(cont.tanks().column_at(&world, at(9)).len(), 1);
}

#[test]
fn breaking_a_tank_drops_its_fluid_and_keeps_the_others() {
    let (reg, mut world, mut cont) = setup();
    for y in 1..=2 {
        put(&reg, &mut world, y, "base:tank");
        fill(&mut cont, &world, y, WATER, 7_000);
    }
    world.drain_events();
    world.set_block(at(1), AIR);
    let events = world.drain_events();
    let drops = cont.on_events(&world, &events);
    assert_eq!(drops.len(), 1);
    assert_eq!(drops[0].fluids, vec![(WATER, 7_000)]);
    let up = cont.tanks().tank_at(&world, at(2)).unwrap();
    assert_eq!(up.read().unwrap().amount(), 7_000);
}

#[test]
fn tank_contents_survive_a_save_round_trip() {
    let (reg, mut world, mut cont) = setup();
    put(&reg, &mut world, 1, "base:tank");
    fill(&mut cont, &world, 1, OIL, 3_000);
    let mut store = Mem::default();
    assert!(cont.save_state(&mut store).is_empty());
    let mut back = Containers::new(&reg, 64);
    assert!(back.load_state(&mut store).is_empty());
    let t = back.tanks().tank_at(&world, at(1)).unwrap();
    assert_eq!(t.read().unwrap().contents(), Some((OIL, 3_000)));
}
