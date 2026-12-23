//! 方块表的基础对齐与连接碰撞测试。

use super::*;

#[test]
fn aligns_by_name_and_treats_unknown_blocks_as_solid_and_unbreakable() {
    let items = mw_sandbox::builtin().unwrap().0;
    let names: Vec<String> = ["base:air", "base:stone", "base:sand", "mod:strange"]
        .map(String::from)
        .into();
    let t = BlockTable::build(&names, &items).unwrap();
    assert_eq!(t.id("base:sand"), Some(BlockId(2)));
    assert!(!t.is_solid(BlockId(0)) && t.is_solid(BlockId(1)) && t.is_solid(BlockId(3)));
    let stone = t.spec(BlockId(1)).unwrap();
    assert_eq!(stone.drops, vec![("cobble".to_owned(), 1)]);
    assert!(stone.tool.is_some(), "stone needs a pickaxe");
    assert!(t.spec(BlockId(2)).unwrap().tool.is_none());
    assert!(t.spec(BlockId(3)).is_none());
}

#[test]
fn override_preserves_partial_shapes_for_pen_fence_and_cables() {
    let items = mw_sandbox::builtin().unwrap().0;
    let names: Vec<String> = [
        "base:air",
        "base:stone",
        "base:pen_fence",
        "base:cable",
        "base:pipe",
        "base:vault_line_light",
        "base:vault_line_light_red",
        "base:vault_line_trunk_red",
        "base:vault_line_light_blue",
    ]
    .map(String::from)
    .into();
    let mut t = BlockTable::build(&names, &items).unwrap();
    let dummy = BreakSpec {
        name: "base:pen_fence".into(),
        hardness_ms: 100,
        tool: None,
        min_tier: 0,
        drops: vec![],
        container: None,
    };
    t.override_block("base:pen_fence", dummy.clone(), true);
    t.override_block(
        "base:cable",
        BreakSpec {
            name: "base:cable".into(),
            ..dummy
        },
        true,
    );

    let mut world = mw_world::World::new();
    world.insert_chunk(mw_world::ChunkPos::new(0, 0, 0), mw_world::Chunk::default());
    let p = mw_world::BlockPos::new(4, 4, 4);
    let pen = t.id("base:pen_fence").unwrap();
    let cable = t.id("base:cable").unwrap();
    world.set_block(p, pen);
    let solo_pen = t.walk_boxes(&world, p).as_slice().to_vec();
    assert!(!solo_pen.is_empty() && solo_pen != [Aabb::FULL]);
    world.set_block(p.neighbor(mw_world::Face::PosX), pen);
    let linked_pen = t.walk_boxes(&world, p).as_slice().to_vec();
    assert!(linked_pen.len() > solo_pen.len());

    world.set_block(p, cable);
    let solo_cable = t.walk_boxes(&world, p).as_slice().to_vec();
    assert!(!solo_cable.is_empty() && solo_cable != [Aabb::FULL]);
    world.set_block(p.neighbor(mw_world::Face::NegX), cable);
    let linked_cable = t.walk_boxes(&world, p).as_slice().to_vec();
    assert!(linked_cable.len() > solo_cable.len());

    // 库网线缆染色连接规则：未染色连各色，同色互连，异色不连。
    let plain = t.id("base:vault_line_light").unwrap();
    let red = t.id("base:vault_line_light_red").unwrap();
    let red_trunk = t.id("base:vault_line_trunk_red").unwrap();
    let blue = t.id("base:vault_line_light_blue").unwrap();
    let mut w = mw_world::World::new();
    w.insert_chunk(mw_world::ChunkPos::new(0, 0, 0), mw_world::Chunk::default());
    w.set_block(p, red);
    let red_solo = t.walk_boxes(&w, p).as_slice().to_vec();
    w.set_block(p.neighbor(mw_world::Face::PosX), blue);
    assert_eq!(t.walk_boxes(&w, p).as_slice(), red_solo.as_slice());
    w.set_block(p.neighbor(mw_world::Face::PosX), plain);
    assert!(t.walk_boxes(&w, p).as_slice().len() > red_solo.len());
    w.set_block(p.neighbor(mw_world::Face::PosX), red_trunk);
    assert!(t.walk_boxes(&w, p).as_slice().len() > red_solo.len());
}
