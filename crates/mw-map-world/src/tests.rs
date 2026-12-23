use super::*;
use mw_coord::{coord, Coord};
use mw_world::{BlockDef, Registry};
use std::collections::HashMap;

const SIDE: Coord = coord(CHUNK);

struct Blocks {
    reg: Registry,
    cells: HashMap<(Coord, Coord, Coord), BlockId>,
    loaded: fn(Coord, Coord, Coord) -> bool,
}

impl BlockSource for Blocks {
    fn block(&self, p: BlockPos) -> Option<BlockId> {
        if !(self.loaded)(p.x, p.y, p.z) {
            return None;
        }
        Some(self.cells.get(&(p.x, p.y, p.z)).copied().unwrap_or(AIR))
    }
    fn registry(&self) -> &dyn BlockRegistry {
        &self.reg
    }
}

fn world(loaded: fn(Coord, Coord, Coord) -> bool) -> Blocks {
    let mut reg = Registry::new();
    let stone = reg.register(BlockDef::solid("base:stone", 1)).unwrap();
    let grass = reg.register(BlockDef::solid("base:grass", 2)).unwrap();
    let water = reg
        .register(BlockDef {
            liquid: true,
            solid: false,
            ..BlockDef::solid("base:water", 3)
        })
        .unwrap();
    let mut cells = HashMap::new();
    for y in 40..=60 {
        cells.insert((0, y, 0), stone); // plain column
        cells.insert((5, y, 0), stone); // lake bed
    }
    cells.insert((0, 61, 0), grass);
    for y in 61..=63 {
        cells.insert((5, y, 0), water);
    }
    Blocks { reg, cells, loaded }
}

#[test]
fn finds_top_solid_and_water_depth() {
    let w = world(|_, _, _| true);
    let top = WorldColumns(&w).column(0, 0, 64).unwrap();
    assert_eq!((top.height, top.water), (61, 0));
    assert_eq!(top.color, color_of("grass"));
    let lake = WorldColumns(&w).column(5, 0, 64).unwrap();
    assert_eq!(lake.height, 60, "bed height, not surface");
    assert_eq!(lake.water, 3, "water blocks at y = 61, 62, 63");
}

#[test]
fn empty_and_unloaded_columns_are_none() {
    let w = world(|_, _, _| true);
    assert_eq!(WorldColumns(&w).column(9, 9, 64), None);
    let unloaded = world(|x, _, _| x != 0);
    assert_eq!(WorldColumns(&unloaded).column(0, 0, 64), None);
    assert!(WorldColumns(&unloaded).column(5, 0, 64).is_some());
}

#[test]
fn store_publishes_reads_and_detects_changes() {
    let w = world(|_, _, _| true);
    let store = ColumnStore::new();
    assert!(
        store.publish(&w, 0, 0, 64),
        "first publish stores the ground"
    );
    assert!(!store.publish(&w, 0, 0, 64), "same ground, nothing changed");
    assert_eq!(store.column(0, 0).map(|c| c.height), Some(61));
    assert_eq!(store.column(5, 0).map(|c| c.water), Some(3));
    assert_eq!(store.column(9, 9), None, "empty column in a stored chunk");
    assert!(
        !store.publish(&w, 3, 3, 64),
        "nothing loaded there, nothing stored"
    );
    assert_eq!(store.len(), 1);
    store.forget(0, 0);
    assert!(store.is_empty());
}

#[test]
fn store_round_trips_deterministically_and_rejects_garbage() {
    let w = world(|_, _, _| true);
    let store = ColumnStore::new();
    store.publish(&w, 0, 0, 64);
    let bytes = store.encode();
    let back = ColumnStore::decode(&bytes).unwrap();
    assert_eq!(back.encode(), bytes);
    assert_eq!(back.column(5, 0), store.column(5, 0));
    assert_eq!(back.explored(), vec![(0, 0)]);
    assert_eq!(
        ColumnStore::decode(&bytes[..bytes.len() - 1]).err(),
        Some(DecodeError)
    );
    assert!(ColumnStore::decode(b"CS\xff\xff\xff\xff").is_err());
    assert!(ColumnStore::decode(b"").is_err());
    let mut extra = bytes.clone();
    extra.push(0);
    assert!(ColumnStore::decode(&extra).is_err());
}

/// 远处的地面存进表里再读回来，坐标和高度都不走样（Issue #2474）。
#[test]
fn far_columns_survive_a_round_trip() {
    for off in [
        2_000_000_000,
        (1 << 31) + 4096,
        99_900_000_000,
        -99_900_000_000,
    ] {
        let Some(off) = mw_coord::from_i64(off) else {
            continue;
        };
        let mut w = world(|_, _, _| true);
        let moved = w
            .cells
            .drain()
            .map(|((x, y, z), b)| ((x + off, y, z - off), b));
        w.cells = moved.collect();
        let store = ColumnStore::new();
        let chunk = (off.div_euclid(SIDE), (-off).div_euclid(SIDE));
        assert!(store.publish(&w, chunk.0, chunk.1, 64));
        let back = ColumnStore::decode(&store.encode()).unwrap();
        assert_eq!(back.explored(), vec![chunk]);
        assert_eq!(back.column(off, -off).map(|c| c.height), Some(61));
        assert_eq!(back.column(off + 5, -off).map(|c| c.water), Some(3));
        let mut sweep = mw_map::Sweep::new(3);
        sweep.aim((off, -off), 64);
        let mut cache = mw_map::MapCache::default();
        assert!(cache
            .refresh(&mut sweep, &WorldColumns(&w), 100)
            .contains(&(off, -off)));
    }
}
