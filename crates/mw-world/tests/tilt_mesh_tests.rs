use std::sync::Arc;

use mw_world::*;

fn world(blocks: &[(BlockPos, BlockId)]) -> World {
    let mut w = World::new();
    w.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::default());
    for &(p, id) in blocks {
        w.set_block(p, id);
    }
    w
}

/// 倾斜的盒子六个面都输出，顶点按倾斜转过：往南倒的细柱，顶端的 z 比底端大。
#[test]
fn a_tilted_post_meshes_six_faces_with_the_top_leaning_south() {
    let post = PartBox {
        aabb: Aabb::new([12, 0, 12], [20, 28, 20]),
        textures: [9; 6],
        tilt: Tilt {
            dir: 2,
            deg: 30,
            pivot: [16, 0, 16],
            shift: [0, 0, 0],
        },
        glow: false,
        flame: false,
    };
    let mut r = Registry::new();
    let id = r
        .register(BlockDef {
            opaque: false,
            solid: false,
            shape: Shape::Parts(Arc::new(PartsShape::new(vec![post], None).unwrap())),
            ..BlockDef::solid("base:post", 9)
        })
        .unwrap();
    let c = BlockPos::new(4, 4, 4);
    let m = FaceCullMesher.mesh(&world(&[(c, id)]), &r, ChunkPos::new(0, 0, 0));
    assert_eq!(m.opaque.vertices.len(), 24, "六个面各四个顶点");
    let (mut bottom, mut top) = (f32::MAX, f32::MIN);
    for v in &m.opaque.vertices {
        let dz = v.pos[2] - 4.5;
        if v.pos[1] < 4.1 {
            bottom = bottom.min(dz);
        }
        if v.pos[1] > 4.5 {
            top = top.max(dz);
        }
    }
    assert!(top > bottom + 0.2, "顶端比底端更靠南：{top} {bottom}");
}

/// 标了灯芯的模型只有灯芯自发光，铁框照常受光；等级很低时也一样。
#[test]
fn only_marked_boxes_glow_when_a_model_marks_its_light() {
    for emission in [4, 14] {
        let part = |min, max, texture, glow| PartBox {
            aabb: Aabb::new(min, max),
            textures: [texture; 6],
            tilt: Tilt::NONE,
            glow,
            flame: false,
        };
        let frame = part([8, 0, 8], [24, 2, 24], 20, false);
        let core = part([12, 4, 12], [20, 16, 20], 21, true);
        let mut r = Registry::new();
        let id = r
            .register(BlockDef {
                opaque: false,
                emission,
                shape: Shape::Parts(Arc::new(PartsShape::new(vec![frame, core], None).unwrap())),
                ..BlockDef::solid("base:lamp", 20)
            })
            .unwrap();
        let c = BlockPos::new(3, 3, 3);
        let m = FaceCullMesher.mesh(&world(&[(c, id)]), &r, ChunkPos::new(0, 0, 0));
        assert!(!m.opaque.vertices.is_empty());
        for v in &m.opaque.vertices {
            assert_eq!(v.flags & FLAG_EMISSIVE != 0, v.texture == 21);
        }
    }
}
