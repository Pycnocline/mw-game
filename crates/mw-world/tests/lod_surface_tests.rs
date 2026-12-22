//! 粗网格里草下面的泥土层数再多，顶面也还是草。
use mw_world::*;

#[test]
fn a_thin_grass_layer_still_covers_the_coarse_top() {
    let mut r = Registry::new();
    let dirt = r.register(BlockDef::solid("base:dirt", 1)).unwrap();
    let grass = r.register(BlockDef::solid("base:grass", 2)).unwrap();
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
            for y in 0..8 {
                let block = if y == 7 { grass } else { dirt };
                w.set_block(BlockPos::new(x, y, z), block);
            }
        }
    }
    FloodLight.update(&mut w, &r);
    for step in [2, 4] {
        let mesh = LodMesher::new(step).mesh(&w, &r, ChunkPos::new(0, 0, 0));
        let top = mesh.opaque.vertices.iter().filter(|v| v.pos[1] == 8.0);
        let textures: Vec<u32> = top.map(|v| v.texture).collect();
        assert!(!textures.is_empty(), "步长 {step}");
        assert!(
            textures.iter().all(|&t| t == 2),
            "步长 {step}：{textures:?}"
        );
    }
}
