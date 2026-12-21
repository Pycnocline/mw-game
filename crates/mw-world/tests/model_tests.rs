//! 整体模型层：登记的整格方块合并成整板。
//!
//! 预期手算：z=5 处一堵 4 宽 3 高 1 厚的石墙（x 0..=3，y 0..=2）。孤立的墙有六个朝向的外露面：
//! 前后各 4×3=12 格合成一块板，左右各 1×3 一块，上下各 4×1 一块，共 6 块板，24 个顶点；
//! 逐格画法则是 12+12+3+3+4+4=38 个单格面。拉伸时每块板的贴图坐标正好是 0..1。

use mw_world::model::{Fit, ModelLayer, ModelMesher};
use mw_world::*;
use std::sync::Arc;

fn registry() -> Registry {
    let mut r = Registry::new();
    r.register(BlockDef::solid("base:stone", 1)).unwrap();
    r.register(BlockDef {
        opaque: false,
        ..BlockDef::solid("base:glass", 2)
    })
    .unwrap();
    r
}

fn wall() -> (World, Vec<BlockPos>) {
    let mut w = World::new();
    w.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::default());
    let mut cells = Vec::new();
    for x in 0..4 {
        for y in 0..3 {
            let p = BlockPos::new(x, y, 5);
            w.set_block(p, BlockId(1));
            cells.push(p);
        }
    }
    (w, cells)
}

fn mesher(fit: Fit) -> (ModelMesher, ModelLayer) {
    let layer = ModelLayer::new(fit);
    let inner: Arc<dyn ChunkMesher + Send + Sync> = Arc::new(GreedyMesher);
    (ModelMesher::new(inner, layer.clone()), layer)
}

#[test]
fn without_a_registered_model_the_inner_mesher_is_untouched() {
    let (w, _) = wall();
    let (m, _) = mesher(Fit::Stretch);
    let c = ChunkPos::new(0, 0, 0);
    assert_eq!(
        m.mesh(&w, &registry(), c),
        GreedyMesher.mesh(&w, &registry(), c)
    );
}

#[test]
fn a_registered_wall_becomes_six_plates_with_stretched_textures() {
    let (w, cells) = wall();
    let (m, layer) = mesher(Fit::Stretch);
    let touched = layer.set(1, &cells);
    assert!(touched.contains(&ChunkPos::new(0, 0, 0)), "所在区块要重建");
    assert!(
        touched.contains(&ChunkPos::new(1, 0, 0)),
        "相邻区块也要重建"
    );
    let mesh = m.mesh(&w, &registry(), ChunkPos::new(0, 0, 0)).opaque;
    assert_eq!(mesh.vertices.len(), 24, "六块板");
    assert!(mesh.vertices.iter().all(|v| v.uv.iter().all(|&c| c <= 1.0)));
    let tall = mesh.vertices.iter().filter(|v| v.uv == [1.0, 1.0]).count();
    assert_eq!(tall, 6, "每块板一个角在 (1,1)");
}

#[test]
fn tile_fit_merges_plates_but_keeps_per_cell_uv() {
    let (w, cells) = wall();
    let (m, layer) = mesher(Fit::Tile);
    layer.set(1, &cells);
    let mesh = m.mesh(&w, &registry(), ChunkPos::new(0, 0, 0)).opaque;
    assert_eq!(mesh.vertices.len(), 24);
    let biggest = mesh
        .vertices
        .iter()
        .map(|v| v.uv[0].max(v.uv[1]))
        .fold(0.0, f32::max);
    assert_eq!(biggest, 4.0, "4 宽的板贴图平铺四次");
}

#[test]
fn removing_the_model_restores_the_plain_mesh() {
    let (w, cells) = wall();
    let (m, layer) = mesher(Fit::Stretch);
    layer.set(1, &cells);
    assert!(!layer.remove(1).is_empty());
    let c = ChunkPos::new(0, 0, 0);
    assert_eq!(
        m.mesh(&w, &registry(), c),
        GreedyMesher.mesh(&w, &registry(), c)
    );
}

#[test]
fn transparent_cells_are_left_to_the_cell_mesher() {
    let (mut w, mut cells) = wall();
    let g = BlockPos::new(0, 3, 5);
    w.set_block(g, BlockId(2));
    cells.push(g);
    let (m, layer) = mesher(Fit::Stretch);
    layer.set(1, &cells);
    let c = ChunkPos::new(0, 0, 0);
    let with = m.mesh(&w, &registry(), c);
    // 玻璃没有被拿掉：它的六个面仍由逐格网格画出（与石墙相邻的面除外，石墙是整板里的不透明格）。
    let plain = GreedyMesher.mesh(&w, &registry(), c);
    let glass_faces = |m: &ChunkMesh| {
        m.opaque
            .vertices
            .iter()
            .chain(&m.translucent.vertices)
            .filter(|v| v.texture == 2)
            .count()
    };
    assert!(glass_faces(&with) > 0);
    assert_eq!(glass_faces(&with), glass_faces(&plain));
}
