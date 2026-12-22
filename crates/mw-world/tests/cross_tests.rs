use mw_world::*;

fn setup() -> (Registry, World) {
    let mut r = Registry::new();
    let stone = r.register(BlockDef::solid("base:stone", 1)).unwrap();
    let flower = r
        .register(BlockDef {
            solid: false,
            opaque: false,
            shape: Shape::Cross(Aabb::new([6, 0, 6], [26, 20, 26])),
            ..BlockDef::solid("base:flower", 2)
        })
        .unwrap();
    let mut w = World::new();
    w.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::default());
    w.set_block(BlockPos::new(4, 0, 4), stone);
    w.set_block(BlockPos::new(4, 1, 4), flower);
    (r, w)
}

#[test]
fn a_plant_meshes_as_two_double_sided_planes() {
    let (r, w) = setup();
    let mesh = FaceCullMesher.mesh(&w, &r, ChunkPos::new(0, 0, 0));
    // 石头 6 面不受花草遮挡；花草是两片四边形，各正反两面。
    let plant: Vec<_> = mesh
        .opaque
        .vertices
        .iter()
        .filter(|v| v.texture == 2)
        .collect();
    assert_eq!(plant.len(), 8);
    assert_eq!(mesh.opaque.vertices.len(), 6 * 4 + 8);
    assert_eq!(mesh.opaque.indices.len(), 6 * 6 + 2 * 12);
}

#[test]
fn a_plant_is_picked_by_its_pixel_bounds_and_hides_nothing() {
    let (r, w) = setup();
    let at = BlockPos::new(4, 1, 4);
    let flower = r.lookup("base:flower").unwrap();
    assert_eq!(
        selection_boxes(&w, &r, at),
        Some(vec![Aabb::new([6, 0, 6], [26, 20, 26])])
    );
    assert!(sight_boxes(&r, flower).is_empty());
    assert!(r.collision_boxes(flower).is_empty());
}

#[test]
fn plants_are_left_out_of_the_coarse_mesh() {
    let (r, w) = setup();
    let mesh = LodMesher::new(2).mesh(&w, &r, ChunkPos::new(0, 0, 0));
    assert!(mesh.opaque.vertices.iter().all(|v| v.texture != 2));
}
