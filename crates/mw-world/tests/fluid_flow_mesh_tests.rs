//! 水面顶点里带的流速：和推动人、物品的那一份一致，跨区块连续。

use mw_world::*;

fn reg() -> (Registry, BlockId, BlockId) {
    let mut r = Registry::new();
    r.register(BlockDef::solid("base:stone", 1)).unwrap();
    let w = r
        .register_fluid(FluidSpec {
            name: "base:water".into(),
            texture: 10,
            class: FluidClass::Water,
            max_flow: 7,
            tick_interval: 5,
            infinite: true,
            translucent: true,
            emission: 0,
            light_filter: 1,
        })
        .unwrap();
    let src = r.fluid_block(w, 8).unwrap();
    let flow = r.fluid_block(w, 4).unwrap();
    (r, src, flow)
}

fn world() -> World {
    let mut w = World::new();
    for y in -1..=1 {
        for z in -1..=1 {
            for x in -1..=1 {
                w.insert_chunk(ChunkPos::new(x, y, z), Chunk::default());
            }
        }
    }
    w
}

fn mesh(mesher: &dyn ChunkMesher, w: &World, r: &Registry) -> ChunkMesh {
    mesher.mesh(w, r, ChunkPos::new(0, 0, 0))
}

#[test]
fn a_sloping_surface_says_which_way_it_flows() {
    let (r, src, flow) = reg();
    let tops = |cells: &[(Coord, Coord, Coord, BlockId)]| {
        let mut w = world();
        for &(x, y, z, id) in cells {
            w.set_block(BlockPos::new(x, y, z), id);
        }
        let out = mesh(&GreedyMesher, &w, &r);
        let on_top = |v: &&Vertex| v.flags & FLAG_LIQUID_SURFACE != 0;
        let tops = out.translucent.vertices.iter().filter(on_top);
        tops.map(|v| (v.pos, v.uv)).collect::<Vec<_>>()
    };
    // 石头围着的水是静的，上面压着水的也一样。
    let mut pool: Vec<_> = (0..5)
        .flat_map(|x| (0..5).map(move |z| (x + 2, 3, z + 2)))
        .map(|(x, y, z)| {
            let inside = (3..6).contains(&x) && (3..6).contains(&z);
            (x, y, z, if inside { src } else { BlockId(1) })
        })
        .collect();
    assert!(tops(&pool).iter().all(|(_, uv)| *uv == [0.; 2]));
    pool.push((4, 4, 4, src));
    assert!(tops(&pool)
        .iter()
        .filter(|(p, _)| p[1] <= 4.)
        .all(|(_, uv)| *uv == [0.; 2]));
    // 水面画的流向就是推动人和物品的那一份：每个角是共用它的几格的平均。
    let cells = [(3, 3, 3, src), (4, 3, 3, flow), (4, 3, 4, flow)];
    let mut w = world();
    for (x, y, z, id) in cells {
        w.set_block(BlockPos::new(x, y, z), id);
    }
    let all = tops(&cells);
    assert!(all.iter().any(|(_, uv)| uv[0].hypot(uv[1]) > 0.5));
    for (pos, uv) in &all {
        let touches = |c: Coord, p: f32| c as f32 == p || (c + 1) as f32 == p;
        let round = cells
            .iter()
            .filter(|c| touches(c.0, pos[0]) && touches(c.2, pos[2]));
        let each: Vec<_> = round
            .map(|c| mw_world::drift(&w, &r, BlockPos::new(c.0, c.1, c.2)))
            .collect();
        for a in 0..2 {
            let mean = each.iter().map(|v| v[a]).sum::<f32>() / each.len() as f32;
            assert!((uv[a] - mean).abs() < 1e-5, "{pos:?} {uv:?}");
        }
    }
    // 跨区块也连着：两个区块在共用的边上算出同样的流向。
    let mut w = world();
    w.set_block(BlockPos::new(coord(CHUNK_SIZE - 2), 3, 3), BlockId(1));
    w.set_block(BlockPos::new(coord(CHUNK_SIZE - 1), 3, 3), src);
    w.set_block(BlockPos::new(coord(CHUNK_SIZE), 3, 3), flow);
    let along = |chunk: i32| {
        let m = GreedyMesher.mesh(&w, &r, ChunkPos::new(coord(chunk), 0, 0));
        let seam = (CHUNK_SIZE * (1 - chunk)) as f32;
        let on_seam = |v: &&Vertex| v.flags & FLAG_LIQUID_SURFACE != 0 && v.pos[0] == seam;
        let near = m.translucent.vertices.iter().filter(on_seam);
        near.map(|v| v.uv).collect::<Vec<_>>()
    };
    let (west, east) = (along(0), along(1));
    assert_eq!((west.len(), east.len()), (2, 2));
    assert!(west.iter().chain(&east).all(|uv| *uv == west[0]) && west[0] != [0.; 2]);
}
