use mw_world::*;

const STONE: BlockId = BlockId(1);
const RED: BlockId = BlockId(2);
const BLUE: BlockId = BlockId(3);
const WHITE_LAMP: BlockId = BlockId(4);

fn lamp(name: &str, tex: u32, color: [u8; 3]) -> BlockDef {
    BlockDef {
        opaque: false,
        emission: 14,
        emission_color: color,
        ..BlockDef::solid(name, tex)
    }
}

fn registry() -> Registry {
    let mut r = Registry::new();
    r.register(BlockDef::solid("base:stone", 1)).unwrap();
    r.register(lamp("base:red", 2, [255, 40, 20])).unwrap();
    r.register(lamp("base:blue", 3, [30, 60, 255])).unwrap();
    r.register(lamp("base:white", 4, WHITE)).unwrap();
    r
}

fn world(extra: &[(BlockPos, BlockId)]) -> World {
    let mut w = World::new();
    for z in -1..=1 {
        for x in -1..=1 {
            for y in -1..=1 {
                w.insert_chunk(ChunkPos::new(x, y, z), Chunk::default());
            }
        }
    }
    for z in -16..32 {
        for x in -16..32 {
            w.set_block(BlockPos::new(x, 0, z), STONE);
        }
    }
    for &(p, id) in extra {
        w.set_block(p, id);
    }
    FloodLight.update(&mut w, &registry());
    w
}

fn tops(m: &ChunkMesh) -> Vec<&Vertex> {
    m.opaque
        .vertices
        .iter()
        .filter(|v| v.face == 2 && v.pos[1] == 1.0)
        .collect()
}

#[test]
fn white_only_world_has_white_tint_everywhere() {
    let r = registry();
    let w = world(&[(BlockPos::new(8, 1, 8), WHITE_LAMP)]);
    let m = FaceCullMesher.mesh(&w, &r, ChunkPos::new(0, 0, 0));
    assert!(m.opaque.vertices.iter().all(|v| v.tint == WHITE));
}

#[test]
fn red_lamp_tints_nearby_floor_red_and_far_floor_white() {
    let r = registry();
    let w = world(&[(BlockPos::new(2, 1, 2), RED)]);
    let m = FaceCullMesher.mesh(&w, &r, ChunkPos::new(0, 0, 0));
    let near = tops(&m)
        .into_iter()
        .find(|v| v.pos[0] == 3.0 && v.pos[2] == 3.0)
        .unwrap();
    assert_eq!(near.tint[0], 255);
    assert!(near.tint[1] < 100 && near.tint[2] < 100, "{:?}", near.tint);
    let far = tops(&m)
        .into_iter()
        .find(|v| v.pos[0] == 15.0 && v.pos[2] == 15.0)
        .unwrap();
    assert_eq!(far.tint, WHITE);
}

#[test]
fn two_colours_blend_between_the_lamps() {
    let r = registry();
    let w = world(&[
        (BlockPos::new(2, 1, 8), RED),
        (BlockPos::new(12, 1, 8), BLUE),
    ]);
    let m = FaceCullMesher.mesh(&w, &r, ChunkPos::new(0, 0, 0));
    let mid = tops(&m)
        .into_iter()
        .find(|v| v.pos[0] == 7.0 && v.pos[2] == 8.0)
        .unwrap();
    assert!(mid.tint[0] > 100 && mid.tint[2] > 100, "{:?}", mid.tint);
}

#[test]
fn greedy_does_not_merge_across_different_tints() {
    let r = registry();
    let w = world(&[(BlockPos::new(2, 1, 2), RED)]);
    let g = GreedyMesher.mesh(&w, &r, ChunkPos::new(0, 0, 0));
    let plain = world(&[]);
    let flat = GreedyMesher.mesh(&plain, &r, ChunkPos::new(0, 0, 0));
    assert!(g.opaque.vertices.len() > flat.opaque.vertices.len());
    assert!(tops(&g).iter().any(|v| v.tint != WHITE));
}
