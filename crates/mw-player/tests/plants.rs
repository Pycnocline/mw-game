use glam::Vec3;
use mw_player::testing::GridView;
use mw_player::CellVec;
use mw_player::{raycast, right_click, Aabb, UseAction, VoxelView, WorldView};
use mw_world::{BlockDef, BlockPos, Chunk, ChunkPos, Registry, World, AIR};

#[test]
fn a_plant_stops_the_ray_and_right_click_replaces_it() {
    let mut w = GridView::flat();
    w.plants.insert(CellVec::new(0, 1, -2));
    w.block(0, 1, -4);
    let hit = raycast(&w, Vec3::new(0.5, 1.5, 0.5), Vec3::NEG_Z, 6.0).unwrap();
    assert_eq!(
        hit.cell,
        CellVec::new(0, 1, -2),
        "射线停在花草上，不穿到后面的方块"
    );
    let body = Aabb::from_feet(Vec3::new(5.0, 1.0, 5.0), 0.3, 1.8);
    let act = right_click(&w, &hit, false, true, Some(&body));
    assert_eq!(
        act,
        Some(UseAction::Place(CellVec::new(0, 1, -2))),
        "放方块直接替换花草"
    );
    assert_eq!(w.break_seconds(hit.cell), Some(1.0), "花草能被挖");
}

#[test]
fn a_plain_air_cell_is_not_selectable() {
    let w = GridView::flat();
    assert!(raycast(&w, Vec3::new(0.5, 1.5, 0.5), Vec3::NEG_Z, 6.0).is_none());
}

#[test]
fn a_block_goes_beside_a_wire_but_into_grass() {
    let mut reg = Registry::new();
    let mut thin = |name: &str, ms: u32| {
        let mut def = BlockDef::solid(name, 0);
        (def.solid, def.opaque, def.break_ms) = (false, false, ms);
        reg.register(def).unwrap()
    };
    let (wire, grass) = (thin("t:wire", 100), thin("t:grass", 0));
    let mut world = World::new();
    world.insert_chunk(ChunkPos { x: 0, y: 0, z: 0 }, Chunk::filled(AIR));
    let body = Aabb::from_feet(Vec3::new(20.0, 1.0, 20.0), 0.3, 1.8);
    let cell = CellVec::new(4, 4, 4);
    for (block, want) in [(wire, cell + CellVec::Z), (grass, cell)] {
        world.set_block_with(BlockPos::new(4, 4, 4), block, &reg);
        let view = WorldView::new(&world, &reg);
        let hit = raycast(&view, Vec3::new(4.5, 4.5, 9.5), Vec3::NEG_Z, 6.0).unwrap();
        assert_eq!(hit.cell, cell);
        let act = right_click(&view, &hit, false, true, Some(&body));
        assert_eq!(act, Some(UseAction::Place(want)));
    }
}
