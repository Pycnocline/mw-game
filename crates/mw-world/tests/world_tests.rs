use mw_world::*;

struct Flat;
impl ChunkSource for Flat {
    fn generate(&self, pos: ChunkPos) -> Chunk {
        Chunk::filled(if pos.y < 0 { BlockId(1) } else { AIR })
    }
}

fn registry() -> Registry {
    let mut r = Registry::new();
    r.register(BlockDef::solid("base:stone", 1)).unwrap();
    r
}

#[test]
fn registry_rejects_duplicates_and_resolves_names() {
    let mut r = registry();
    assert_eq!(r.lookup("base:stone"), Some(BlockId(1)));
    assert!(r.register(BlockDef::solid("base:stone", 2)).is_err());
    assert!(!r.is_opaque(AIR) && r.is_opaque(BlockId(1)));
    assert_eq!(r.break_ms(BlockId(1)), 1000);
    assert_eq!(r.break_ms(AIR), UNBREAKABLE);
    let water = BlockDef {
        solid: false,
        opaque: false,
        liquid: true,
        ..BlockDef::solid("base:water", 2)
    };
    let w = r.register(water).unwrap();
    assert!(r.is_liquid(w) && !r.is_liquid(BlockId(1)) && !r.is_usable(w));
}

#[test]
fn set_block_emits_events_and_dirties_neighbors() {
    let mut w = World::new();
    w.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::default());
    w.insert_chunk(ChunkPos::new(-1, 0, 0), Chunk::default());
    w.drain_events();
    w.take_dirty();
    assert_eq!(w.set_block(BlockPos::new(100, 0, 0), BlockId(1)), None);
    assert_eq!(w.set_block(BlockPos::new(0, 5, 5), BlockId(1)), Some(AIR));
    assert_eq!(
        w.take_dirty(),
        vec![ChunkPos::new(-1, 0, 0), ChunkPos::new(0, 0, 0)]
    );
    assert_eq!(
        w.drain_events(),
        vec![WorldEvent::BlockChanged {
            pos: BlockPos::new(0, 5, 5),
            old: AIR,
            new: BlockId(1)
        }]
    );
    // 相同方块不产生事件。
    w.set_block(BlockPos::new(0, 5, 5), BlockId(1));
    assert!(w.drain_events().is_empty() && w.take_dirty().is_empty());
}

#[test]
fn loader_loads_nearest_first_and_unloads_far() {
    let loader = ChunkLoader::new(2, 1);
    let mut w = World::new();
    let plan = loader.plan(&w, BlockPos::new(0, 0, 0));
    assert_eq!(plan.load[0], ChunkPos::new(0, 0, 0));
    assert!(plan
        .load
        .windows(2)
        .all(|p| p[0].dist_sq(ChunkPos::new(0, 0, 0)) <= p[1].dist_sq(ChunkPos::new(0, 0, 0))));
    let n = loader.update(&mut w, &Flat, BlockPos::new(0, 0, 0), 10, |_, _| {});
    assert_eq!(n, 10);
    while loader.update(&mut w, &Flat, BlockPos::new(0, 0, 0), 64, |_, _| {}) > 0 {}
    assert!(loader.plan(&w, BlockPos::new(0, 0, 0)).load.is_empty());
    // 玩家远行后旧区块被卸载并交还保存。
    let mut saved = Vec::new();
    loader.update(&mut w, &Flat, BlockPos::new(1000, 0, 0), 0, |p, _| {
        saved.push(p)
    });
    assert!(saved.contains(&ChunkPos::new(0, 0, 0)));
    assert_eq!(w.loaded_count(), 0);
}

#[test]
fn loader_hysteresis_keeps_boundary_chunks() {
    let loader = ChunkLoader::new(2, 1);
    let mut w = World::new();
    while loader.update(&mut w, &Flat, BlockPos::new(0, 0, 0), 64, |_, _| {}) > 0 {}
    // 向 +x 移动一个区块：-2 列超出半径但在滞后范围内，保留。
    let plan = loader.plan(&w, BlockPos::new(16, 0, 0));
    assert!(plan.unload.is_empty());
    assert!(!plan.load.is_empty());
}

#[test]
fn single_block_mesh_has_six_faces() {
    let r = registry();
    let mut w = World::new();
    w.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::default());
    w.set_block(BlockPos::new(3, 3, 3), BlockId(1));
    let m = FaceCullMesher.mesh(&w, &r, ChunkPos::new(0, 0, 0)).opaque;
    assert_eq!((m.vertices.len(), m.indices.len()), (24, 36));
    assert!(m.vertices.iter().all(|v| v.ao == 0));
}

#[test]
fn adjacent_blocks_hide_shared_faces_across_chunks() {
    let r = registry();
    let mut w = World::new();
    w.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::default());
    w.insert_chunk(ChunkPos::new(1, 0, 0), Chunk::default());
    w.set_block(BlockPos::new(15, 0, 0), BlockId(1));
    w.set_block(BlockPos::new(16, 0, 0), BlockId(1));
    let a = FaceCullMesher.mesh(&w, &r, ChunkPos::new(0, 0, 0)).opaque;
    let b = FaceCullMesher.mesh(&w, &r, ChunkPos::new(1, 0, 0)).opaque;
    assert_eq!(a.vertices.len() / 4, 5);
    assert_eq!(b.vertices.len() / 4, 5);
}

#[test]
fn ao_darkens_corner_next_to_wall_and_winding_is_outward() {
    let r = registry();
    let mut w = World::new();
    w.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::default());
    w.set_block(BlockPos::new(5, 5, 5), BlockId(1));
    w.set_block(BlockPos::new(5, 6, 5 + 1), BlockId(1)); // 与顶面相邻的侧壁
    let m = FaceCullMesher.mesh(&w, &r, ChunkPos::new(0, 0, 0)).opaque;
    let top: Vec<_> = m
        .vertices
        .iter()
        .filter(|v| v.face == 2 && v.pos[1] == 6.0 && v.pos[0] < 7.0 && v.pos[2] <= 6.0)
        .collect();
    assert!(top.iter().any(|v| v.ao > 0));
    for tri in m.indices.chunks(3) {
        let p: Vec<[f32; 3]> = tri.iter().map(|&i| m.vertices[i as usize].pos).collect();
        let f = Face::ALL[m.vertices[tri[0] as usize].face as usize].normal();
        let (a, b) = (
            [p[1][0] - p[0][0], p[1][1] - p[0][1], p[1][2] - p[0][2]],
            [p[2][0] - p[0][0], p[2][1] - p[0][1], p[2][2] - p[0][2]],
        );
        let cross = [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ];
        let dot = cross[0] * f[0] as f32 + cross[1] * f[1] as f32 + cross[2] * f[2] as f32;
        assert!(dot > 0.0, "三角形朝向应与面法线一致");
    }
}

#[test]
fn corner_neighbours_are_marked_dirty_for_meshing() {
    // 顶点环境遮蔽与光照会采样到棱、角相邻的区块，它们也要重建。
    let mut w = World::new();
    for c in ChunkPos::new(0, 0, 0)
        .neighbors26()
        .into_iter()
        .chain([ChunkPos::new(0, 0, 0)])
    {
        w.insert_chunk(c, Chunk::filled(AIR));
    }
    w.take_dirty();
    // 区块 (0,0,0) 的角上改一个方块：七个同侧邻居（面、棱、角）都应脏。
    w.set_block(BlockPos::new(15, 15, 15), BlockId(1));
    let dirty = w.take_dirty();
    assert!(
        dirty.contains(&ChunkPos::new(1, 1, 1)),
        "corner chunk not dirty: {dirty:?}"
    );
    assert!(dirty.contains(&ChunkPos::new(1, 1, 0)));
    assert!(dirty.contains(&ChunkPos::new(1, 0, 0)));
    assert_eq!(dirty.len(), 8);
    // 区块内部的改动不连累邻居。
    w.set_block(BlockPos::new(8, 8, 8), BlockId(1));
    assert_eq!(w.take_dirty(), vec![ChunkPos::new(0, 0, 0)]);
    // 新区块插入时，26 个邻居都要重建。
    w.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    assert_eq!(w.take_dirty().len(), 27);
}

#[test]
fn stale_region_light_is_discarded_and_recomputed() {
    use mw_world::{apply_region, compute_region, FloodLight, LightEngine};
    let reg = registry();
    let mut w = World::new();
    let c = ChunkPos::new(0, 0, 0);
    w.insert_chunk(c, Chunk::filled(AIR));
    FloodLight.update(&mut w, &reg);
    let before = w.light_revision(c);
    let region = compute_region(&w, &reg, c);
    // 算光照期间方块被改：修订号变化，旧结果不能写回。
    w.set_block(BlockPos::new(3, 3, 3), BlockId(1));
    assert_ne!(w.light_revision(c), before);
    let _ = w.take_light_dirty();
    let changed = apply_region(&mut w, c, region);
    assert!(changed.is_empty());
    assert!(w.light_dirty(c), "过时结果丢弃后要重新排队");
    assert_eq!(
        w.light(BlockPos::new(3, 3, 3)).sky,
        15,
        "世界里的光照没被旧结果改写"
    );
    FloodLight.update(&mut w, &reg);
    assert_eq!(w.light(BlockPos::new(3, 3, 3)).sky, 0);
}
