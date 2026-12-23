//! 篝火探矿：看得到多远、按多少排序、什么都没有时不乱报。

use mw_sandbox::campfire::{
    is_campfire, register_campfire_blocks, survey, CAMPFIRE, FLAMES, SURVEY_DEPTH, SURVEY_RADIUS,
};
use mw_world::{coord, BlockDef, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World};

fn setup() -> (Registry, World) {
    let mut reg = Registry::new();
    for (i, f) in FLAMES.iter().enumerate() {
        reg.register(BlockDef::solid(f.ore_block, i as u32 + 1))
            .unwrap();
    }
    register_campfire_blocks(&mut reg).unwrap();
    let mut world = World::new();
    for x in -2..=2 {
        for y in -2..=2 {
            for z in -2..=2 {
                world.insert_chunk(ChunkPos::new(x, y, z), Chunk::default());
            }
        }
    }
    (reg, world)
}

fn ore(world: &mut World, reg: &Registry, name: &str, at: [i32; 3]) {
    let id = reg.lookup(name).unwrap();
    world.set_block(BlockPos::new(coord(at[0]), coord(at[1]), coord(at[2])), id);
}

#[test]
fn the_most_common_ore_colours_the_fire_first() {
    let (reg, mut world) = setup();
    let at = BlockPos::new(0, 20, 0);
    assert!(survey(&world, &reg, at).is_empty());
    ore(&mut world, &reg, "base:ore_copper", [3, 10, 3]);
    ore(&mut world, &reg, "base:ore_tin", [4, 0, 4]);
    ore(&mut world, &reg, "base:ore_tin", [4, 1, 4]);
    let fires: Vec<_> = survey(&world, &reg, at).iter().map(|f| f.fire).collect();
    assert_eq!(fires, ["base:campfire_tin", "base:campfire_copper"]);
}

#[test]
fn ore_out_of_reach_or_above_the_fire_is_not_reported() {
    let (reg, mut world) = setup();
    let at = BlockPos::new(0, 30, 0);
    ore(
        &mut world,
        &reg,
        "base:ore_iron",
        [SURVEY_RADIUS + 1, 25, 0],
    );
    ore(&mut world, &reg, "base:ore_iron", [0, 31, 0]);
    ore(
        &mut world,
        &reg,
        "base:ore_iron",
        [0, 30 - SURVEY_DEPTH - 1, 0],
    );
    assert!(survey(&world, &reg, at).is_empty());
    ore(
        &mut world,
        &reg,
        "base:ore_iron",
        [SURVEY_RADIUS, 30 - SURVEY_DEPTH, 0],
    );
    assert_eq!(survey(&world, &reg, at).len(), 1);
}

#[test]
fn every_colour_is_a_campfire_that_drops_the_same_item() {
    let (items, _) = mw_sandbox::builtin().unwrap();
    for name in FLAMES.iter().map(|f| f.fire).chain([CAMPFIRE]) {
        assert!(is_campfire(name));
        let drop = mw_sandbox::mapping::drop_for_block(&items, name);
        assert_eq!(drop.as_deref(), Some("campfire"), "{name}");
    }
    assert!(FLAMES.iter().all(|f| items.id(f.ore_item).is_some()));
}
