//! 跨区块的一整片冰：里面不该立着侧面。
use mw_world::*;

const HOME: ChunkPos = ChunkPos { x: 0, y: 0, z: 0 };

/// 冰面铺满 3×3 个区块，下面是水。
fn lake() -> (Registry, World) {
    lake_at(11)
}

/// 冰铺在第 `level` 格高。
fn lake_at(level: i32) -> (Registry, World) {
    let mut r = Registry::new();
    let kind = r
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
    let water = r.fluid_block(kind, 8).unwrap();
    let mut ice = BlockDef::solid("base:ice", 11);
    ice.opaque = false;
    ice.translucent = true;
    let ice = r.register(ice).unwrap();
    let mut w = World::new();
    for y in -1..=1 {
        for z in -1..=1 {
            for x in -1..=1 {
                w.insert_chunk(ChunkPos::new(x, y, z), Chunk::default());
            }
        }
    }
    for z in -16..32 {
        for x in -16..32 {
            for y in 0..level {
                w.set_block(BlockPos::new(x, coord(y), z), water);
            }
            w.set_block(BlockPos::new(x, coord(level), z), ice);
        }
    }
    (r, w)
}

/// 竖着的半透明面有几个顶点。
fn walls(mesh: &ChunkMesh) -> usize {
    let upright = |v: &&Vertex| Face::ALL[usize::from(v.face)].axes().0[1] == 0;
    mesh.translucent.vertices.iter().filter(upright).count()
}

/// 朝上的 `texture` 面都有多高。
fn tops(mesh: &ChunkMesh, texture: u32) -> Vec<f32> {
    let up = |v: &&Vertex| Face::ALL[usize::from(v.face)] == Face::PosY && v.texture == texture;
    mesh.translucent
        .vertices
        .iter()
        .filter(up)
        .map(|v| v.pos[1])
        .collect()
}

#[test]
fn a_sheet_of_ice_has_no_walls_at_chunk_borders() {
    let (r, w) = lake();
    let is_coarse = |c: ChunkPos| c.x > 0 || c.z < 0;
    let beside_coarse = CoarseView::new(&w, &is_coarse);
    for m in [&FaceCullMesher as &dyn ChunkMesher, &GreedyMesher] {
        assert_eq!(walls(&m.mesh(&w, &r, HOME)), 0);
        assert_eq!(walls(&m.mesh(&beside_coarse, &r, HOME)), 0, "挨着粗区块");
    }
}

#[test]
fn a_frozen_lake_stays_frozen_and_level_far_away() {
    // 天然海面的冰在偶数格：最细的粗格里冰和空气各半，水在下面那个粗格。
    for (level, step) in [(10, 2), (10, 4), (11, 2), (11, 4), (11, 8)] {
        let (r, w) = lake_at(level);
        let mesh = LodMesher::new(step).mesh(&w, &r, HOME);
        assert_eq!(walls(&mesh), 0, "{level} {step}");
        let ice = tops(&mesh, 11);
        let top = level as f32 + 1.;
        assert!(
            !ice.is_empty() && ice.iter().all(|y| *y == top),
            "{level} {step}：{ice:?}"
        );
        assert!(
            tops(&mesh, 10).iter().all(|y| *y < top),
            "{level} {step}：水面盖过了冰"
        );
    }
}

#[test]
fn ice_that_really_ends_still_has_a_side() {
    let (r, mut w) = lake();
    for z in 0..16 {
        w.set_block(BlockPos::new(16, 11, z), AIR);
    }
    assert!(walls(&GreedyMesher.mesh(&w, &r, HOME)) > 0);
}
