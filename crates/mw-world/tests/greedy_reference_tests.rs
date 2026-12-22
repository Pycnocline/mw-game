//! 批量网格器与逐格参照写法逐顶点、逐索引核对：随机世界里混入各种画法的方块，
//! 覆盖邻区缺失、粗区块接缝、整体模型、叶簇和装饰草。

mod mesh_kit;

use mesh_kit::{random_world, registry, Rng, HOME};
use mw_world::face::{emit_quad, FaceInfo, Sampler};
use mw_world::model::{Fit, ModelLayer, ModelMesher};
use mw_world::*;
use std::sync::Arc;

const S: usize = CHUNK_SIZE as usize;

/// 各轴下标，次序为法线、u、v。
fn axes(face: Face) -> [usize; 3] {
    let (n, u, v) = face.axes();
    [n, u, v].map(|d| d.iter().position(|&c| c != 0).unwrap())
}

/// 逐格查每一面，再用最直白的写法合并。只含整方块面。
fn reference(s: &Sampler, r: &dyn BlockRegistry) -> ChunkMesh {
    let mut out = ChunkMesh::default();
    for face in Face::ALL {
        let axes = axes(face);
        for layer in 0..S {
            let at = |i: usize, j: usize| {
                let mut c = [0; 3];
                for (a, v) in axes.into_iter().zip([layer, i, j]) {
                    c[a] = v as i32;
                }
                c
            };
            let mut cells: Vec<Option<(FaceInfo, bool)>> = Vec::new();
            for k in 0..S * S {
                let pos = HOME.origin().offset(at(k % S, k / S));
                let translucent = r.is_translucent(s.block(pos));
                cells.push(s.face_info(pos, face).map(|f| (f, translucent)));
            }
            for k in 0..S * S {
                let Some((info, translucent)) = cells[k] else {
                    continue;
                };
                let (i, j) = (k % S, k / S);
                let (mut w, mut h) = (1, 1);
                let same = |i: usize, j: usize| cells[j * S + i] == cells[k];
                while info.uniform() && i + w < S && same(i + w, j) {
                    w += 1;
                }
                while info.uniform() && j + h < S && (i..i + w).all(|i| same(i, j + h)) {
                    h += 1;
                }
                for row in j..j + h {
                    cells[row * S + i..][..w].fill(None);
                }
                let mesh = if translucent {
                    &mut out.translucent
                } else {
                    &mut out.opaque
                };
                emit_quad(mesh, at(i, j), face, &info, w as i32, h as i32);
            }
        }
    }
    out
}

/// 参照网格的整方块面必须是 `got` 的开头，其余部分与逐面网格器的附加部分相同。
fn check(world: &dyn BlockAccess, r: &dyn BlockRegistry, detail: MeshDetail, what: &str) {
    let got = GreedyMesher.mesh_detail(world, r, HOME, detail);
    let s = Sampler::new(world, r, HOME).with_detail(detail);
    let want = reference(&s, r);
    let faces = FaceCullMesher.mesh_detail(world, r, HOME, detail);
    let cubes = |t: bool| {
        let all = (0..CHUNK_VOLUME).flat_map(|i| {
            let p = LocalPos::from_index(i);
            let pos = HOME.origin().offset([p.x, p.y, p.z].map(i32::from));
            Face::ALL.map(|f| (pos, f))
        });
        let shown =
            all.filter(|&(p, f)| r.is_translucent(s.block(p)) == t && s.face_info(p, f).is_some());
        shown.count()
    };
    for (got, want, faces, t) in [
        (&got.opaque, &want.opaque, &faces.opaque, false),
        (
            &got.translucent,
            &want.translucent,
            &faces.translucent,
            true,
        ),
    ] {
        let (v, i) = (want.vertices.len(), want.indices.len());
        assert_eq!(got.vertices[..v], want.vertices, "{what}：顶点");
        assert_eq!(got.indices[..i], want.indices, "{what}：索引");
        let n = cubes(t);
        assert_eq!(
            got.vertices[v..],
            faces.vertices[4 * n..],
            "{what}：附加顶点"
        );
        let shift = |m: &MeshData, from: usize, base: usize| -> Vec<u32> {
            m.indices[from..].iter().map(|x| x - base as u32).collect()
        };
        assert_eq!(
            shift(got, i, v),
            shift(faces, 6 * n, 4 * n),
            "{what}：附加索引"
        );
    }
}

/// 每次被调用都核对一遍，用来套在整体模型里面，看它给出的“挖空”视图。
struct Checking;

impl ChunkMesher for Checking {
    fn mesh_detail(
        &self,
        world: &dyn BlockAccess,
        r: &dyn BlockRegistry,
        chunk: ChunkPos,
        detail: MeshDetail,
    ) -> ChunkMesh {
        assert_eq!(chunk, HOME);
        check(world, r, detail, "整体模型内层");
        GreedyMesher.mesh_detail(world, r, chunk, detail)
    }
}

const DETAILS: [MeshDetail; 2] = [
    MeshDetail {
        bushy_leaves: false,
        cover: 0,
    },
    MeshDetail {
        bushy_leaves: true,
        cover: 3,
    },
];

#[test]
fn random_worlds_mesh_exactly_like_the_cell_by_cell_reference() {
    let (r, ids) = registry();
    let mut rng = Rng(2031);
    let (mut flipped, mut merged) = (0, 0);
    for round in 0..24 {
        let noise = [0, 5, 60, 600][round % 4];
        let mut w = random_world(&mut rng, &r, &ids, noise);
        if round % 3 == 1 {
            // 有的邻区还没载入。
            for _ in 0..8 {
                let c = HOME.neighbors26()[rng.below(26)];
                w.remove_chunk(c);
            }
        }
        for detail in DETAILS {
            check(&w, &r, detail, &format!("第 {round} 轮"));
        }
        let coarse = |c: ChunkPos| c.x == 1 || c.z == -1;
        check(
            &CoarseView::new(&w, &coarse),
            &r,
            DETAILS[1],
            &format!("第 {round} 轮，接粗区块"),
        );
        let models = ModelLayer::new(Fit::Tile);
        let cells: Vec<BlockPos> = (0..600)
            .map(|i| BlockPos::new(i % 10 + 10, i / 10 % 6, i / 60 + 3))
            .collect();
        models.set(1, &cells);
        ModelMesher::new(Arc::new(Checking), models).mesh_detail(&w, &r, HOME, DETAILS[1]);
        let m = GreedyMesher.mesh(&w, &r, HOME).opaque;
        flipped += m.indices.chunks(6).filter(|i| i[0] % 4 == 1).count();
        merged += m.vertices.chunks(4).filter(|q| q[2].uv[0] > 1.).count();
    }
    assert!(
        flipped > 100 && merged > 100,
        "场景里要有换对角线（{flipped}）和合并（{merged}）的面"
    );
}

#[test]
fn sealed_and_invisible_chunks_are_empty_but_one_gap_shows() {
    let (r, ids) = registry();
    let stone = ids[1];
    let mut w = World::new();
    for c in HOME.neighbors26().into_iter().chain([HOME]) {
        w.insert_chunk(c, Chunk::filled(stone));
    }
    w.set_block(BlockPos::new(5, 5, 5), ids[2]);
    let mesh = |w: &World| GreedyMesher.mesh(w, &r, HOME);
    assert_eq!(mesh(&w), ChunkMesh::default());
    check(&w, &r, DETAILS[0], "全实心");
    // 六个方向各开一格，都要露出一面。
    for f in Face::ALL {
        let p = BlockPos::new(7, 7, 7).offset(f.normal().map(|v| v * 9));
        let edge = BlockPos::new(p.x.clamp(-1, 16), p.y.clamp(-1, 16), p.z.clamp(-1, 16));
        let old = w.set_block(edge, AIR);
        assert_eq!(mesh(&w).opaque.vertices.len(), 4, "{f:?}");
        check(&w, &r, DETAILS[0], "开一格");
        w.set_block(edge, old.unwrap_or(stone));
    }
    // 不透明的多盒模型自己要画，不能当成实心跳过。
    let engine = r.lookup("base:engine").unwrap();
    w.set_block(BlockPos::new(3, 3, 3), engine);
    check(&w, &r, DETAILS[0], "含不透明模型");
    w.insert_chunk(HOME, Chunk::default());
    assert_eq!(mesh(&w), ChunkMesh::default());
}
