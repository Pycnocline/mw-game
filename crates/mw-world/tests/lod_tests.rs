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
    r.register(BlockDef {
        opaque: false,
        waving: true,
        ..BlockDef::solid("base:leaves", 3)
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
fn air_votes_and_ties_go_to_the_visible_block() {
    let r = registry();
    let fill = |n: i32| {
        world(move |w| {
            for i in 0..n {
                w.set_block(
                    BlockPos::new(coord(i % 4), coord((i / 4) % 4), coord(i / 16)),
                    STONE,
                );
            }
        })
    };
    let mesh = |w: &World| LodMesher::new(4).mesh(w, &r, ChunkPos::new(0, 0, 0));
    // 一个粗格有 64 个方块：10 个方块对 54 个空气，空气赢，不画。
    assert!(mesh(&fill(10)).opaque.is_empty());
    assert!(mesh(&fill(31)).opaque.is_empty());
    // 平票（32 对 32）可见方块赢，多于一半更是。
    assert!(!mesh(&fill(32)).opaque.is_empty());
    assert!(!mesh(&fill(40)).opaque.is_empty());
    assert!(mesh(&world(|_| {})).opaque.is_empty());
}

#[test]
fn lone_sand_block_does_not_raise_the_coarse_surface() {
    let r = registry();
    let w = world(|w| {
        slab(w);
        w.set_block(BlockPos::new(2, 8, 2), STONE);
    });
    let m = LodMesher::new(4).mesh(&w, &r, ChunkPos::new(0, 0, 0));
    assert!(
        m.opaque.vertices.iter().all(|v| v.pos[1] <= 8.0),
        "地表仍在 y=8"
    );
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

#[test]
fn fine_chunk_next_to_coarse_chunk_draws_its_boundary_faces() {
    let r = registry();
    let w = world(slab);
    let fine = ChunkPos::new(0, 0, 0);
    let plain = FaceCullMesher.mesh(&w, &r, fine);
    let is_coarse = |c: ChunkPos| c == ChunkPos::new(1, 0, 0);
    let view = CoarseView::new(&w, &is_coarse);
    let seamed = FaceCullMesher.mesh(&view, &r, fine);
    let side = |m: &ChunkMesh| m.opaque.vertices.iter().filter(|v| v.face == 0).count();
    assert_eq!(side(&plain), 0, "实心邻居：不画侧面");
    assert_eq!(
        side(&seamed),
        8 * 16 * 4,
        "粗邻居读作空气：画出 8 层 × 16 格的侧面"
    );
    let g = GreedyMesher.mesh(&view, &r, fine);
    assert!(g.opaque.vertices.iter().any(|v| v.face == 0));
    // 其他方向的邻居不受影响。
    let other = |m: &ChunkMesh| m.opaque.vertices.iter().filter(|v| v.face == 1).count();
    assert_eq!(other(&plain), other(&seamed));
}

#[test]
fn coarse_water_surface_matches_the_fine_surface() {
    let r = registry();
    // 水填到 y=14（含），真实水面在 15.0。粗格的上沿在 16，顶面要落回 15。
    let w = world(|w| {
        for z in 0..16 {
            for x in 0..16 {
                for y in 0..=14 {
                    w.set_block(BlockPos::new(x, y, z), WATER);
                }
            }
        }
    });
    let c = ChunkPos::new(0, 0, 0);
    let top = |m: mw_world::ChunkMesh| {
        m.translucent
            .vertices
            .iter()
            .filter(|v| v.flags & FLAG_LIQUID_SURFACE != 0)
            .map(|v| v.pos[1])
            .fold(0.0f32, f32::max)
    };
    let fine = top(FaceCullMesher.mesh(&w, &r, c));
    assert_eq!(fine, 15.0);
    for step in [2, 4, 8] {
        assert_eq!(
            top(LodMesher::new(step).mesh(&w, &r, c)),
            fine,
            "步长 {step}"
        );
    }
}

#[test]
fn crowns_get_a_pillar_instead_of_floating() {
    let r = registry();
    let lowest = |block: BlockId| {
        // 4×4×4 的一团方块悬在 y=8..11，下面全是空气。
        let w = world(|w| {
            for z in 0..4 {
                for x in 0..4 {
                    for y in 8..12 {
                        w.set_block(BlockPos::new(x, y, z), block);
                    }
                }
            }
        });
        let m = LodMesher::new(4).mesh(&w, &r, ChunkPos::new(0, 0, 0));
        m.opaque
            .vertices
            .iter()
            .chain(m.translucent.vertices.iter())
            .map(|v| v.pos[1])
            .fold(f32::MAX, f32::min)
    };
    assert_eq!(lowest(BlockId(3)), 0.0, "树冠下补柱到 y=0");
    assert_eq!(lowest(STONE), 8.0, "实心块悬空不补");
}

#[test]
fn thin_trunks_still_hold_up_their_crowns() {
    // 和世界生成里的树叶一样：镂空、不摆动。
    let mut r = registry();
    let leaves = r
        .register(BlockDef {
            opaque: false,
            ..BlockDef::solid("base:cutout", 4)
        })
        .unwrap();
    let tree = |crown: bool| {
        world(move |w| {
            slab(w);
            for y in 8..14 {
                w.set_block(BlockPos::new(5, y, 5), STONE);
            }
            for (x, z) in (3..8).flat_map(|x| (3..8).map(move |z| (x, z))) {
                for y in 14..17 {
                    if crown {
                        w.set_block(BlockPos::new(x, y, z), leaves);
                    }
                }
            }
        })
    };
    for step in [2, 4] {
        let sides_at_waist = |w: &World| {
            let m = LodMesher::new(step).mesh(w, &r, ChunkPos::new(0, 0, 0));
            let low = |v: &&mw_world::Vertex| v.face != 2 && v.face != 3 && v.pos[1] == 8.0;
            m.opaque
                .vertices
                .iter()
                .filter(low)
                .any(|v| v.pos[0] < 16.0 && v.pos[0] > 0.0)
        };
        assert!(sides_at_waist(&tree(true)), "步长 {step}：树干接着树冠");
        assert!(!sides_at_waist(&tree(false)), "步长 {step}：孤立细柱不放大");
    }
}
