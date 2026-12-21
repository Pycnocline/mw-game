//! 实用方块接线：升降台纵列查找与薄板查找，用最小的方块表与世界验证。

use mw_items::tools_utility_blocks_later::Lift;
use mw_mod_blocks::utility::{lift_to, pad_under, BOUNCE_PAD, LIFT_PAD};
use mw_world::{BlockDef, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

fn fixture() -> (Registry, World) {
    let mut reg = Registry::new();
    for k in [LIFT_PAD, BOUNCE_PAD] {
        reg.register(BlockDef::solid(&format!("base:{k}"), 1))
            .unwrap();
    }
    let mut world = World::new();
    for cy in 0..4 {
        world.insert_chunk(ChunkPos::new(0, cy, 0), Chunk::filled(AIR));
    }
    (reg, world)
}

fn put(world: &mut World, reg: &Registry, key: &str, at: BlockPos) {
    world.set_block_with(at, reg.lookup(&format!("base:{key}")).unwrap(), reg);
}

#[test]
fn lift_goes_to_the_nearest_pad_within_thirty_two_cells() {
    let (reg, mut w) = fixture();
    // 同一纵列 y=2、9、41、80 四块：2 到 9 相隔 7，9 到 41 恰好 32，41 到 80 相隔 39。
    for y in [2, 9, 41, 80] {
        put(&mut w, &reg, LIFT_PAD, BlockPos::new(4, y, 4));
    }
    // 别的纵列的升降台不算。
    put(&mut w, &reg, LIFT_PAD, BlockPos::new(5, 20, 4));
    let at = |y| BlockPos::new(4, y, 4);
    assert_eq!(lift_to(&w, &reg, at(2), Lift::Up), Some(9));
    assert_eq!(lift_to(&w, &reg, at(9), Lift::Up), Some(41));
    assert_eq!(lift_to(&w, &reg, at(41), Lift::Up), None, "39 格超出 32");
    assert_eq!(lift_to(&w, &reg, at(41), Lift::Down), Some(9));
    assert_eq!(lift_to(&w, &reg, at(2), Lift::Down), None);
}

#[test]
fn a_pad_is_found_in_the_feet_cell_or_the_cell_below() {
    let (reg, mut w) = fixture();
    put(&mut w, &reg, BOUNCE_PAD, BlockPos::new(1, 5, 1));
    let found = |y| pad_under(&w, &reg, BlockPos::new(1, y, 1), BOUNCE_PAD);
    assert_eq!(found(5), Some(BlockPos::new(1, 5, 1)), "薄板：脚在同一格");
    assert_eq!(found(6), Some(BlockPos::new(1, 5, 1)), "整格：脚在上一格");
    assert_eq!(found(7), None);
    assert_eq!(pad_under(&w, &reg, BlockPos::new(1, 5, 1), LIFT_PAD), None);
}
