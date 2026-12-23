use glam::Vec3;
use mw_player::CellVec;
use mw_player::{
    raycast, right_click, Aabb, Medium, PlayerConfig, UseAction, VoxelView, WorldView,
};
use mw_world::block::UNBREAKABLE;
use mw_world::{BlockDef, BlockPos, Chunk, ChunkPos, Registry, World};

fn setup() -> (World, Registry) {
    let mut reg = Registry::new();
    let stone = reg.register(BlockDef::solid("base:stone", 1)).unwrap();
    let bedrock = reg
        .register(BlockDef {
            break_ms: UNBREAKABLE,
            ..BlockDef::solid("base:bedrock", 2)
        })
        .unwrap();
    let water = reg
        .register(BlockDef {
            solid: false,
            liquid: true,
            ..BlockDef::solid("base:water", 3)
        })
        .unwrap();
    let panel = reg
        .register(BlockDef {
            usable: true,
            ..BlockDef::solid("base:panel", 4)
        })
        .unwrap();
    let mut w = World::new();
    w.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::default());
    w.set_block(BlockPos::new(1, 1, 1), stone);
    w.set_block(BlockPos::new(2, 1, 1), bedrock);
    w.set_block(BlockPos::new(3, 1, 1), water);
    w.set_block(BlockPos::new(4, 1, 1), panel);
    (w, reg)
}

#[test]
fn maps_registry_properties() {
    let (w, reg) = setup();
    let v = WorldView::new(&w, &reg);
    let c = |x| CellVec::new(x, 1, 1);
    assert_eq!(v.medium(c(0)), Medium::Air);
    assert_eq!(v.medium(c(1)), Medium::Solid);
    assert_eq!(v.medium(c(3)), Medium::Liquid);
    assert_eq!(v.break_seconds(c(1)), Some(1.0));
    assert_eq!(v.break_seconds(c(2)), None);
    assert!(v.usable(c(4)) && !v.usable(c(1)));
}

#[test]
fn unloaded_chunks_are_solid_and_not_placeable() {
    let (w, reg) = setup();
    let v = WorldView::new(&w, &reg);
    let far = CellVec::new(100, 1, 1);
    assert_eq!(v.medium(far), Medium::Solid);
    assert!(!v.replaceable(far));
}

#[test]
fn ray_and_placement_through_real_world() {
    let (w, reg) = setup();
    let v = WorldView::new(&w, &reg);
    let hit = raycast(&v, Vec3::new(0.5, 1.5, 1.5), Vec3::X, 5.0).unwrap();
    assert_eq!(
        (hit.cell, hit.normal),
        (CellVec::new(1, 1, 1), CellVec::NEG_X)
    );
    let body = Aabb::from_feet(
        Vec3::new(8.5, 5.0, 8.5),
        PlayerConfig::default().radius,
        1.8,
    );
    assert_eq!(
        right_click(&v, &hit, true, true, Some(&body)),
        Some(UseAction::Place(CellVec::new(0, 1, 1)))
    );
}

#[test]
fn maps_fluid_class_and_flowing_height() {
    use mw_world::{FluidClass, FluidSpec};
    let mut reg = Registry::new();
    let water_kind = reg
        .register_fluid(FluidSpec {
            name: "base:water".into(),
            texture: 1,
            class: FluidClass::Water,
            max_flow: 7,
            tick_interval: 5,
            infinite: true,
            translucent: true,
            emission: 0,
            light_filter: 0,
        })
        .unwrap();
    let lava_kind = reg
        .register_fluid(FluidSpec {
            name: "base:lava".into(),
            texture: 2,
            class: FluidClass::Lava,
            max_flow: 3,
            tick_interval: 30,
            infinite: false,
            translucent: false,
            emission: 15,
            light_filter: 0,
        })
        .unwrap();
    let mut w = World::new();
    w.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::default());
    use mw_world::BlockRegistry;
    let water_src = reg.fluid_block(water_kind, 8).unwrap();
    let water_low = reg.fluid_block(water_kind, 2).unwrap();
    let lava_src = reg.fluid_block(lava_kind, 8).unwrap();
    w.set_block(BlockPos::new(1, 1, 1), water_src);
    w.set_block(BlockPos::new(2, 1, 1), water_low);
    w.set_block(BlockPos::new(3, 1, 1), lava_src);
    let v = WorldView::new(&w, &reg);
    assert_eq!(v.medium(CellVec::new(1, 1, 1)), Medium::Liquid);
    assert_eq!(v.medium(CellVec::new(3, 1, 1)), Medium::Lava);
    assert!((v.fluid_height(CellVec::new(2, 1, 1)) - mw_world::level_height(2)).abs() < 1e-4);
}
