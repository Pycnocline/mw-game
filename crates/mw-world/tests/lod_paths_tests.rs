//! 粗网格整块取方块的快路径，与逐格问世界的慢路径逐顶点相同。

mod mesh_kit;

use mesh_kit::{random_world, registry, Rng, HOME};
use mw_world::*;

/// 不给区块引用的视图，网格器只能逐格问。
struct Plain<'a>(&'a World);

impl BlockAccess for Plain<'_> {
    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        self.0.block(pos)
    }

    fn light(&self, pos: BlockPos) -> Light {
        self.0.light(pos)
    }
}

fn check(w: &World, r: &Registry, what: &str) -> usize {
    let mut quads = 0;
    for step in [1, 2, 4, 8, 16] {
        for home in [HOME, ChunkPos::new(0, 1, 0), ChunkPos::new(0, -1, 0)] {
            let fast = LodMesher::new(step).mesh(w, r, home);
            let slow = LodMesher::new(step).mesh(&Plain(w), r, home);
            assert_eq!(fast, slow, "{what}，并 {step} 格，区块 {home:?}");
            quads += fast.opaque.vertices.len() / 4;
        }
    }
    quads
}

#[test]
fn whole_chunks_and_single_cells_give_the_same_coarse_mesh() {
    let (r, ids) = registry();
    let mut rng = Rng(2036);
    let mut quads = 0;
    for noise in [0, 0, 3, 40, 300] {
        let mut w = random_world(&mut rng, &r, &ids, noise);
        quads += check(&w, &r, &format!("杂点 {noise}‰"));
        // 邻区没载入。
        w.remove_chunk(ChunkPos::new(1, 0, 0));
        w.remove_chunk(ChunkPos::new(0, 1, 0));
        quads += check(&w, &r, &format!("杂点 {noise}‰、缺邻区"));
    }
    assert!(quads > 1000, "场景里要有足够多的面，现在 {quads}");
}

#[test]
fn buried_chunks_draw_nothing_until_a_side_opens() {
    let (r, ids) = registry();
    let mut w = World::new();
    for (i, c) in HOME.neighbors26().into_iter().chain([HOME]).enumerate() {
        w.insert_chunk(c, Chunk::filled(ids[1 + i % 2]));
    }
    assert_eq!(check(&w, &r, "埋住"), 5 * 2, "上下两块各露出外侧一面");
    let side = ChunkPos::new(1, 0, 0);
    w.insert_chunk(side, Chunk::default());
    let mesh = LodMesher::new(4).mesh(&w, &r, HOME);
    assert_eq!(mesh.opaque.vertices.len(), 4, "只露出朝空处的一面");
    w.remove_chunk(side);
    let mesh = LodMesher::new(4).mesh(&w, &r, HOME);
    assert_eq!(mesh.opaque.vertices.len(), 4, "没载入的邻区按空气算");
}
