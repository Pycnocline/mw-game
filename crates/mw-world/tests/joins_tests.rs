//! 玻璃按相邻同种方块换贴图。贴图编号取 100（另一种玻璃取 200）加开口位：1 左、2 右、4 上、8 下（从外面看）。

use mw_world::mesh::{ChunkMesh, MeshData};
use mw_world::*;
use std::sync::Arc;

const EDGE: u32 = 50;

fn joined(def: BlockDef, part: u32, first: u32) -> BlockDef {
    BlockDef {
        opaque: false,
        translucent: true,
        finish: BlockFinish {
            joins: Some(Joins {
                part,
                tiles: std::array::from_fn(|i| first + i as u32),
            }),
            ..BlockFinish::default()
        },
        ..def
    }
}

/// 1 是整块玻璃，2 是另一种玻璃，3 是玻璃板。
fn registry() -> Registry {
    let mut r = Registry::new();
    r.register(joined(BlockDef::solid("base:glass", 7), 7, 100))
        .unwrap();
    r.register(joined(BlockDef::solid("base:other", 8), 8, 200))
        .unwrap();
    let part = |lo, hi| PartBox {
        aabb: Aabb::new(lo, hi),
        textures: [9, 9, EDGE, EDGE, 9, 9],
        tilt: Tilt::NONE,
        glow: false,
        flame: false,
    };
    let arm = [part([18, 0, 14], [32, 32, 18])];
    let arms = Arms {
        group: 31,
        boxes: Face::ALL.map(|f| match f {
            Face::PosY | Face::NegY => Vec::new(),
            _ => rotate_arm(&arm, f),
        }),
    };
    let shape = PartsShape::new(vec![part([14, 0, 14], [18, 32, 18])], Some(arms)).unwrap();
    let pane = BlockDef {
        shape: Shape::Parts(Arc::new(shape)),
        ..joined(BlockDef::solid("base:pane", 9), 9, 100)
    };
    r.register(pane).unwrap();
    r.update(BlockId(1), |d| d.link_groups = 1 << 31).unwrap();
    r
}

fn mesh(cells: &[(i32, i32, i32, u32)]) -> ChunkMesh {
    let mut w = World::new();
    for x in -1..=1 {
        w.insert_chunk(ChunkPos::new(x, 0, 0), Chunk::default());
    }
    for &(x, y, z, id) in cells {
        w.set_block(BlockPos::new(coord(x), coord(y), coord(z)), BlockId(id));
    }
    let (r, home) = (registry(), ChunkPos::new(0, 0, 0));
    let out = GreedyMesher.mesh(&w, &r, home);
    let plain = FaceCullMesher.mesh(&w, &r, home);
    assert_eq!(textures(&out.translucent), textures(&plain.translucent));
    out
}

/// 每个面朝向、起点格和贴图，排好序。
fn textures(m: &MeshData) -> Vec<(u8, [i32; 3], u32)> {
    let mut out: Vec<_> = m
        .vertices
        .chunks(4)
        .map(|q| {
            let low = |a: usize| q.iter().map(|v| v.pos[a]).fold(f32::MAX, f32::min).floor() as i32;
            (q[0].face, [low(0), low(1), low(2)], q[0].texture)
        })
        .collect();
    out.sort_unstable();
    out
}

fn face(m: &ChunkMesh, face: u8) -> Vec<u32> {
    let all = textures(&m.translucent);
    all.iter().filter(|f| f.0 == face).map(|f| f.2).collect()
}

#[test]
fn a_lone_block_keeps_its_whole_frame() {
    let m = mesh(&[(5, 5, 5, 1)]);
    assert!(textures(&m.translucent).iter().all(|f| f.2 == 100));
}

#[test]
fn two_blocks_side_by_side_open_towards_each_other_on_both_sides_of_the_wall() {
    let m = mesh(&[(5, 5, 5, 1), (6, 5, 5, 1)]);
    // 南面看过去东边在右手，北面看过去东边在左手。
    assert_eq!(face(&m, 4), [102, 101]);
    assert_eq!(face(&m, 5), [101, 102]);
    // 顶面贴图的右边朝东。
    assert_eq!(face(&m, 2), [102, 101]);
}

#[test]
fn stacked_blocks_open_upwards_and_downwards() {
    let m = mesh(&[(5, 5, 5, 1), (5, 6, 5, 1)]);
    for side in [0, 1, 4, 5] {
        assert_eq!(face(&m, side), [104, 108], "面 {side}");
    }
}

#[test]
fn another_kind_of_glass_and_a_chunk_border_are_told_apart() {
    let m = mesh(&[(5, 5, 5, 1), (6, 5, 5, 2)]);
    assert_eq!(face(&m, 4), [100, 200]);
    let m = mesh(&[(-1, 5, 5, 1), (0, 5, 5, 1)]);
    assert_eq!(face(&m, 4), [101]);
}

#[test]
fn a_row_of_panes_joins_and_its_free_ends_are_capped() {
    let m = mesh(&[(5, 5, 5, 3), (6, 5, 5, 3), (7, 5, 5, 3)]);
    // 东西两头各一个断面，两块之间没有面。
    assert_eq!((face(&m, 0), face(&m, 1)), (vec![EDGE], vec![EDGE]));
    let south = face(&m, 4);
    assert!(south.contains(&102) && south.contains(&103) && south.contains(&101));
    assert!(!south.contains(&100));
}

#[test]
fn a_lone_pane_is_framed_on_every_side() {
    let m = mesh(&[(5, 5, 5, 3)]);
    assert!(textures(&m.translucent).iter().all(|f| f.2 == EDGE));
}

#[test]
fn an_arm_with_nothing_above_it_keeps_its_top_and_its_line() {
    // 下面那块往东伸，上面那块往南伸：各自的臂在交界处都露着。
    let m = mesh(&[(5, 5, 5, 3), (6, 5, 5, 3), (5, 6, 5, 3), (5, 6, 6, 3)]);
    let all = textures(&m.translucent);
    let top = all.iter().filter(|f| f.0 == 2 && f.1 == [5, 6, 5]);
    assert_eq!(top.count(), 1, "下面那块东臂的顶面");
    let bottom = all.iter().filter(|f| f.0 == 3 && f.1 == [5, 6, 5]);
    assert_eq!(bottom.count(), 1, "上面那块南臂的底面");
}

#[test]
fn a_pane_against_whole_glass_leaves_that_face_to_the_glass() {
    let m = mesh(&[(5, 5, 5, 3), (6, 5, 5, 1)]);
    let all = textures(&m.translucent);
    let between = all.iter().filter(|f| f.0 == 0 && f.1[0] == 6);
    assert_eq!(between.count(), 0);
}
