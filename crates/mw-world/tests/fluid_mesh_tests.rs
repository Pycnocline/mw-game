use mw_world::*;

fn reg() -> (Registry, BlockId, BlockId) {
    let mut r = Registry::new();
    r.register(BlockDef::solid("base:stone", 1)).unwrap();
    let w = r
        .register_fluid(FluidSpec {
            name: "base:water".into(),
            texture: 10,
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
fn single_source_has_lowered_top_and_goes_to_translucent_group() {
    let (r, src, _) = reg();
    let mut w = world();
    w.set_block(BlockPos::new(3, 3, 3), src);
    for m in [&FaceCullMesher as &dyn ChunkMesher, &GreedyMesher] {
        let out = mesh(m, &w, &r);
        assert!(out.opaque.is_empty());
        assert_eq!(out.translucent.vertices.len(), 24);
        let top: Vec<_> = out
            .translucent
            .vertices
            .iter()
            .filter(|v| v.flags & FLAG_LIQUID_SURFACE != 0)
            .collect();
        assert_eq!(top.len(), 4);
        assert!(top
            .iter()
            .all(|v| (v.pos[1] - (3.0 + SOURCE_HEIGHT)).abs() < 1e-6));
    }
}

#[test]
fn adjacent_cells_share_no_inner_faces_and_edges_match() {
    let (r, src, flow) = reg();
    let mut w = world();
    w.set_block(BlockPos::new(3, 3, 3), src);
    w.set_block(BlockPos::new(4, 3, 3), flow);
    let out = mesh(&FaceCullMesher, &w, &r).translucent;
    assert_eq!(out.vertices.len() / 4, 10);
    // 共用边（x = 4）两侧的顶面角高度一致。
    let top_on_edge: Vec<f32> = out
        .vertices
        .iter()
        .filter(|v| v.flags & FLAG_LIQUID_SURFACE != 0 && v.pos[0] == 4.0)
        .map(|v| v.pos[1])
        .collect();
    assert_eq!(top_on_edge.len(), 4);
    assert!(top_on_edge
        .iter()
        .all(|&y| (y - top_on_edge[0]).abs() < 1e-6));
}

#[test]
fn covered_cell_is_full_height_and_has_no_top() {
    let (r, src, _) = reg();
    let mut w = world();
    w.set_block(BlockPos::new(3, 3, 3), src);
    w.set_block(BlockPos::new(3, 4, 3), src);
    let out = mesh(&FaceCullMesher, &w, &r).translucent;
    let max_y = out.vertices.iter().map(|v| v.pos[1]).fold(0.0, f32::max);
    assert!((max_y - (4.0 + SOURCE_HEIGHT)).abs() < 1e-6);
    // 下层顶面不输出，侧面升到 y = 4。
    assert!(out.vertices.iter().any(|v| (v.pos[1] - 4.0).abs() < 1e-6));
    assert_eq!(out.vertices.len() / 4, 5 + 5);
}

#[test]
fn water_dims_sky_light_by_depth() {
    let (r, src, _) = reg();
    let mut w = world();
    for y in 0..4 {
        for z in 0..16 {
            for x in 0..16 {
                w.set_block(BlockPos::new(x, y, z), src);
            }
        }
    }
    FloodLight.update(&mut w, &r);
    let sky = |y: i32| w.light(BlockPos::new(8, y, 8)).sky;
    assert_eq!(sky(4), 15);
    assert_eq!((sky(3), sky(2), sky(1), sky(0)), (14, 12, 10, 8));
}

#[test]
fn winding_of_fluid_faces_points_outward() {
    let (r, src, flow) = reg();
    let mut w = world();
    w.set_block(BlockPos::new(3, 3, 3), src);
    w.set_block(BlockPos::new(4, 3, 3), flow);
    let m = mesh(&FaceCullMesher, &w, &r).translucent;
    for tri in m.indices.chunks(3) {
        let p: Vec<[f32; 3]> = tri.iter().map(|&i| m.vertices[i as usize].pos).collect();
        let f = Face::ALL[m.vertices[tri[0] as usize].face as usize].normal();
        let a = [p[1][0] - p[0][0], p[1][1] - p[0][1], p[1][2] - p[0][2]];
        let b = [p[2][0] - p[0][0], p[2][1] - p[0][1], p[2][2] - p[0][2]];
        let c = [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ];
        let dot = c[0] * f[0] as f32 + c[1] * f[1] as f32 + c[2] * f[2] as f32;
        assert!(dot >= 0.0, "三角形朝向应向外或退化");
    }
}

/// 水跨进粗区块时，边界上不立水墙：邻居真是水、真是岸都一样，真是空气才画侧面。
#[test]
fn water_beside_a_coarse_chunk_has_no_wall_unless_it_really_ends_there() {
    let (r, src, _) = reg();
    let stone = BlockId(1);
    let is_coarse = |c: ChunkPos| c == ChunkPos::new(1, 0, 0);
    let walls = |beyond: BlockId| {
        let mut w = World::new();
        for x in 0..2 {
            w.insert_chunk(ChunkPos::new(x, 0, 0), Chunk::default());
        }
        for z in 0..16 {
            for x in 0..32 {
                w.set_block(BlockPos::new(x, 7, z), stone);
                w.set_block(BlockPos::new(x, 8, z), if x < 16 { src } else { beyond });
            }
        }
        let view = CoarseView::new(&w, &is_coarse);
        [&FaceCullMesher as &dyn ChunkMesher, &GreedyMesher].map(|mesher| {
            let m = mesher.mesh(&view, &r, ChunkPos::new(0, 0, 0));
            // 石底朝粗区块的侧面照画，盖住粗细之间的缝。
            assert!(m.opaque.vertices.iter().any(|v| v.face == 0));
            let side = m.translucent.vertices.iter().filter(|v| v.face == 0);
            side.count()
        })
    };
    assert_eq!(walls(src), [0; 2]);
    assert_eq!(walls(stone), [0; 2]);
    assert_eq!(walls(AIR), [16 * 4; 2]);
}

/// 加载范围的边上，水不朝没载入的那边画侧面：那边多半还是水。粗细网格都一样。
#[test]
fn water_at_the_edge_of_the_loaded_world_has_no_wall() {
    let (r, src, _) = reg();
    let mut w = World::new();
    w.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::default());
    for z in 0..16 {
        for x in 0..16 {
            w.set_block(BlockPos::new(x, 7, z), BlockId(1));
            w.set_block(BlockPos::new(x, 8, z), src);
            w.set_block(BlockPos::new(x, 9, z), src);
        }
    }
    let (lod2, lod4) = (LodMesher::new(2), LodMesher::new(4));
    for mesher in [&FaceCullMesher as &dyn ChunkMesher, &GreedyMesher, &lod2] {
        let m = mesh(mesher, &w, &r);
        let sides = m.translucent.vertices.iter().filter(|v| v.face != 2);
        assert_eq!(sides.count(), 0);
        assert!(m.translucent.vertices.iter().any(|v| v.face == 2));
    }
    // 旁边真是空气时照画，上沿不高过水面。
    w.insert_chunk(ChunkPos::new(1, 0, 0), Chunk::default());
    for mesher in [&lod2, &lod4] {
        let m = mesh(mesher, &w, &r);
        let height = |face: u8| {
            let on = m
                .translucent
                .vertices
                .iter()
                .filter(move |v| v.face == face);
            on.map(|v| v.pos[1]).fold(f32::MIN, f32::max)
        };
        assert_eq!((height(0), height(1)), (height(2), f32::MIN));
        assert_eq!(height(2), 10.);
    }
}

/// 上面的区块没载入时，贴着区块顶的水面照画。
#[test]
fn water_under_an_unloaded_chunk_keeps_its_surface() {
    let (r, src, _) = reg();
    let mut w = World::new();
    w.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::default());
    w.set_block(BlockPos::new(4, 15, 4), src);
    for mesher in [&FaceCullMesher as &dyn ChunkMesher, &GreedyMesher] {
        let m = mesh(mesher, &w, &r);
        let top = m.translucent.vertices.iter().filter(|v| v.face == 2);
        assert_eq!(top.count(), 4);
    }
}
