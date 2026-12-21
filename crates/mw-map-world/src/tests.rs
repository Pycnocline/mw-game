use super::*;
use mw_world::{BlockDef, Registry};
use std::collections::HashMap;

struct Blocks {
    reg: Registry,
    cells: HashMap<(i32, i32, i32), BlockId>,
    loaded: fn(i32, i32, i32) -> bool,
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

fn world(loaded: fn(i32, i32, i32) -> bool) -> Blocks {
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
