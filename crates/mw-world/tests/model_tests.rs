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

#[test]
fn a_plate_table_limits_the_skin_to_listed_blocks_and_swaps_their_texture() {
    // 同一堵墙，正中一格换成“控制器”（不在板表里，贴图 3）。石头（贴图 1）按表改用整板外观（贴图 9）。
    let mut r = registry();
    r.register(BlockDef::solid("base:ctrl", 3)).unwrap();
    r.register(BlockDef::solid("base:plate", 9)).unwrap();
    let (mut w, cells) = wall();
    w.set_block(BlockPos::new(1, 1, 5), BlockId(3));
    let layer = ModelLayer::new(Fit::Stretch)
        .with_plates([(BlockId(1), (BlockId(4), Fit::Stretch))].into());
    let m = ModelMesher::new(Arc::new(GreedyMesher), layer.clone());
    layer.set(1, &cells);
    let v = m.mesh(&w, &r, ChunkPos::new(0, 0, 0)).opaque.vertices;
    assert!(v.iter().all(|v| v.texture != 1), "石头不再用自己的贴图");
    assert!(v.iter().any(|v| v.texture == 9), "整板用板表里的贴图");
    // 控制器格只剩前后两个外露面，四周被墙遮住：2 面 × 4 顶点。
    assert_eq!(v.iter().filter(|v| v.texture == 3).count(), 8);
}

#[test]
fn sync_changes_only_what_differs() {
    let (w, cells) = wall();
    let (m, layer) = mesher(Fit::Stretch);
    let owners = |a: &[BlockPos], b: &[BlockPos]| {
        std::collections::BTreeMap::from([(1u64, a.to_vec()), (2u64, b.to_vec())])
    };
    // 两个整体：整堵墙，和一块不相干的远处格子。
    let far = [BlockPos::new(30, 1, 30)];
    assert!(!layer.sync(&owners(&cells, &far)).is_empty());
    assert_eq!(layer.sync(&owners(&cells, &far)), vec![], "没变就不重建");
    let plated = m.mesh(&w, &registry(), ChunkPos::new(0, 0, 0)).opaque;
    assert_eq!(plated.vertices.len(), 24);
    // 撤掉整体 2，只有它所在区块要重建，墙的画法不变。
    let mut now = owners(&cells, &far);
    now.remove(&2);
    let touched = layer.sync(&now);
    assert!(touched.contains(&ChunkPos::new(0, 0, 0)));
    assert!(!touched.contains(&ChunkPos::new(-1, 0, -1)));
    assert_eq!(
        m.mesh(&w, &registry(), ChunkPos::new(0, 0, 0)).opaque,
        plated
    );
    // 全部撤掉，回到逐格画法。
    layer.sync(&Default::default());
    assert_eq!(
        m.mesh(&w, &registry(), ChunkPos::new(0, 0, 0)),
        GreedyMesher.mesh(&w, &registry(), ChunkPos::new(0, 0, 0))
    );
}

#[test]
fn a_framed_plate_keeps_a_fixed_width_border_whatever_its_size() {
    // 同一堵 4×3 的墙：六块板各切成 3×3 共 16 个顶点，边框固定 1/8 格，贴图坐标只取 0、1/8、7/8、1。
    let (w, cells) = wall();
    let mut r = registry();
    r.register(BlockDef::solid("base:plate", 9)).unwrap();
    let layer =
        ModelLayer::new(Fit::Tile).with_plates([(BlockId(1), (BlockId(3), Fit::Frame))].into());
    let m = ModelMesher::new(Arc::new(GreedyMesher), layer.clone());
    layer.set(1, &cells);
    let mesh = m.mesh(&w, &r, ChunkPos::new(0, 0, 0)).opaque;
    assert_eq!(mesh.vertices.len(), 6 * 16);
    assert_eq!(mesh.indices.len(), 6 * 9 * 6);
    let steps = [0.0, 0.125, 0.875, 1.0];
    assert!(mesh
        .vertices
        .iter()
        .all(|v| v.uv.iter().all(|c| steps.contains(c))));
    // 前后两面宽 4：沿 x 的切点在 0、1/8、3 又 7/8、4；左右两面宽 1：切点在 0、1/8、7/8、1。
    let xs: std::collections::BTreeSet<_> = mesh
        .vertices
        .iter()
        .filter(|v| v.face == 4 || v.face == 5)
        .map(|v| (v.pos[0] * 1000.0) as i32)
        .collect();
    assert_eq!(xs.into_iter().collect::<Vec<_>>(), [0, 125, 3875, 4000]);
}
