use mw_world::*;

const STONE: BlockId = BlockId(1);
const WATER: BlockId = BlockId(2);

fn registry() -> Registry {
    let mut r = Registry::new();
    r.register(BlockDef::solid("base:stone", 1)).unwrap();
    r.register(BlockDef {
        opaque: false,
        solid: false,
        liquid: true,
        translucent: true,
        ..BlockDef::solid("base:water", 2)
    })
    .unwrap();
    r
}

fn world(f: impl Fn(&mut World)) -> World {
    let mut w = World::new();
    for z in -1..=1 {
        for x in -1..=1 {
            for y in -1..=1 {
                w.insert_chunk(ChunkPos::new(x, y, z), Chunk::default());
            }
        }
    }
    f(&mut w);
    FloodLight.update(&mut w, &registry());
    w
}

fn slab(w: &mut World) {
    for z in -16..32 {
        for x in -16..32 {
            for y in 0..8 {
                w.set_block(BlockPos::new(x, y, z), STONE);
            }
        }
    }
}

#[test]
fn flat_ground_is_far_cheaper_than_fine_mesh() {
    let r = registry();
    let w = world(slab);
    let c = ChunkPos::new(0, 0, 0);
    let fine = FaceCullMesher.mesh(&w, &r, c);
    let lod = LodMesher::new(4).mesh(&w, &r, c);
    assert_eq!(fine.opaque.vertices.len(), 16 * 16 * 2 * 4, "顶面加底面");
    assert_eq!(lod.opaque.vertices.len(), 2 * 4, "顶面与底面各合成一个矩形");
    assert!(lod.translucent.is_empty());
}

#[test]
fn quads_are_scaled_to_block_units() {
    let r = registry();
    let w = world(slab);
    let m = LodMesher::new(4).mesh(&w, &r, ChunkPos::new(0, 0, 0));
    let top: Vec<_> = m.opaque.vertices.iter().filter(|v| v.face == 2).collect();
    assert!(!top.is_empty());
    assert!(top.iter().all(|v| v.pos[1] == 8.0));
    assert!(top.iter().all(|v| (0.0..=16.0).contains(&v.pos[0])));
    assert!(top.iter().any(|v| v.uv == [16.0, 16.0]));
    assert!(m
        .opaque
        .indices
        .iter()
        .all(|&i| (i as usize) < m.opaque.vertices.len()));
}

#[test]
fn majority_block_decides_cell_and_air_is_skipped() {
    let r = registry();
    let w = world(|w| {
        // 粗格 (0,0,0)（step=4）里只有 10 个方块：少于半数也算，只要是出现最多的可见方块。
        for i in 0..10 {
            w.set_block(BlockPos::new(i % 4, (i / 4) % 4, 0), STONE);
        }
    });
    let m = LodMesher::new(4).mesh(&w, &r, ChunkPos::new(0, 0, 0));
    assert!(!m.opaque.is_empty());
    let empty = world(|_| {});
    assert!(LodMesher::new(4)
        .mesh(&empty, &r, ChunkPos::new(0, 0, 0))
        .opaque
        .is_empty());
}

#[test]
fn water_goes_to_translucent_and_step_is_clamped() {
    let r = registry();
    let w = world(|w| {
        for z in 0..16 {
            for x in 0..16 {
                w.set_block(BlockPos::new(x, 0, z), WATER);
            }
        }
    });
    let m = LodMesher::new(2).mesh(&w, &r, ChunkPos::new(0, 0, 0));
    assert!(m.opaque.is_empty() && !m.translucent.is_empty());
    assert!(m
        .translucent
        .vertices
        .iter()
        .any(|v| v.flags & FLAG_LIQUID_SURFACE != 0));
    assert_eq!(LodMesher::new(100).step(), 16);
    assert_eq!(LodMesher::new(0).step(), 1);
    assert_eq!(LodMesher::new(6).step(), 4);
}

#[test]
fn flat_ground_has_no_side_faces_across_chunk_seams() {
    let r = registry();
    let w = world(slab);
    let a = LodMesher::new(4).mesh(&w, &r, ChunkPos::new(0, 0, 0));
    assert!(a
        .opaque
        .vertices
        .iter()
        .all(|v| v.face != 0 && v.face != 1 && v.face != 4 && v.face != 5));
}

#[test]
fn lit_differences_split_merged_quads() {
    let r = registry();
    let w = world(|w| {
        slab(w);
        w.set_block(BlockPos::new(2, 8, 2), STONE);
    });
    let m = LodMesher::new(4).mesh(&w, &r, ChunkPos::new(0, 0, 0));
    let tops = m
        .opaque
        .vertices
        .iter()
        .filter(|v| v.face == 2 && v.pos[1] == 8.0)
        .count();
    assert!(tops >= 4, "顶面仍然存在");
    assert!(m
        .opaque
        .indices
        .iter()
        .all(|&i| (i as usize) < m.opaque.vertices.len()));
}
