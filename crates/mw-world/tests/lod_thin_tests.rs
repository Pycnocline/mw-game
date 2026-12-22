//! 粗网格里的细柱和薄楼板要保住，地面不能因此长高。
use mw_world::*;

const STONE: BlockId = BlockId(1);

fn registry() -> Registry {
    let mut r = Registry::new();
    r.register(BlockDef::solid("base:stone", 1)).unwrap();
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

/// 某个粗网格里竖直方向上有面的高度范围。
fn tall(mesh: &ChunkMesh) -> Option<[f32; 2]> {
    let ys = mesh.opaque.vertices.iter().map(|v| v.pos[1]);
    ys.fold(None, |r: Option<[f32; 2]>, y| {
        Some(r.map_or([y; 2], |[a, b]| [a.min(y), b.max(y)]))
    })
}

#[test]
fn a_thin_pillar_and_a_thin_deck_survive_but_keep_one_cell() {
    let r = registry();
    let w = world(|w| {
        for y in 0..16 {
            w.set_block(BlockPos::new(5, y, 6), STONE);
        }
        for x in -4..20 {
            for z in 9..16 {
                w.set_block(BlockPos::new(x, 13, z), STONE);
            }
        }
    });
    for step in [2, 4] {
        let mesh = LodMesher::new(step).mesh(&w, &r, ChunkPos::new(0, 0, 0));
        assert_eq!(
            tall(&mesh),
            Some([0.0, 16.0]),
            "柱子从底到顶都在，步长 {step}"
        );
        let foot = mesh.opaque.vertices.iter().filter(|v| v.pos[1] == 0.0);
        let xs: Vec<f32> = foot.map(|v| v.pos[0]).collect();
        let wide = xs.iter().copied().fold(0.0, f32::max) - xs.iter().copied().fold(99.0, f32::min);
        assert_eq!(wide, step as f32, "柱子只占一个粗格");
    }
}

#[test]
fn a_pillar_across_a_grid_line_is_not_doubled() {
    let r = registry();
    let w = world(|w| {
        for y in 0..16 {
            for (x, z) in [(3, 3), (4, 3), (3, 4), (4, 4)] {
                w.set_block(BlockPos::new(x, y, z), STONE);
            }
        }
    });
    let mesh = LodMesher::new(4).mesh(&w, &r, ChunkPos::new(0, 0, 0));
    let far = mesh.opaque.vertices.iter().map(|v| v.pos[0]);
    assert_eq!(far.fold(0.0, f32::max), 4.0);
}

#[test]
fn a_ridge_on_the_ground_does_not_grow() {
    let r = registry();
    let flat = world(slab);
    let ridge = world(|w| {
        slab(w);
        for x in -16..32 {
            w.set_block(BlockPos::new(x, 8, 5), STONE);
        }
    });
    let c = ChunkPos::new(0, 0, 0);
    let mesh = |w: &World| LodMesher::new(4).mesh(w, &r, c).opaque.vertices.len();
    assert_eq!(mesh(&flat), mesh(&ridge));
}
