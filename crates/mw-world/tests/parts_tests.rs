use std::sync::Arc;

use mw_world::*;

/// 测试里的坐标按 1/16 写，这里放大成 1/32。
fn h(a: [u8; 3]) -> [u8; 3] {
    a.map(|v| v * 2)
}

fn pb(min: [u8; 3], max: [u8; 3], t: [u32; 6]) -> PartBox {
    PartBox {
        aabb: Aabb::new(h(min), h(max)),
        textures: t,
        tilt: Tilt::NONE,
        glow: false,
        flame: false,
    }
}

/// 连接段：中心 4×4×4 的核，臂朝 +X 伸出 6 格，端面（+X）用纹理 90。
fn link_shape() -> PartsShape {
    let core = pb([6, 6, 6], [10, 10, 10], [10; 6]);
    let arm = pb([10, 6, 6], [16, 10, 10], [90, 91, 92, 92, 92, 92]);
    let boxes: [Vec<PartBox>; 6] = Face::ALL.map(|f| rotate_arm(std::slice::from_ref(&arm), f));
    PartsShape::new(vec![core], Some(Arms { group: 3, boxes })).unwrap()
}

fn registry() -> (Registry, BlockId, BlockId, BlockId) {
    let mut r = Registry::new();
    let stone = r.register(BlockDef::solid("base:stone", 1)).unwrap();
    let link = r
        .register(BlockDef {
            solid: false,
            opaque: false,
            shape: Shape::Parts(Arc::new(link_shape())),
            ..BlockDef::solid("base:link", 2)
        })
        .unwrap();
    let post = r
        .register(BlockDef {
            opaque: false,
            link_groups: 1 << 3,
            shape: Shape::Parts(Arc::new(
                PartsShape::new(vec![pb([1, 0, 1], [15, 14, 15], [20; 6])], None).unwrap(),
            )),
            ..BlockDef::solid("base:post", 3)
        })
        .unwrap();
    (r, stone, link, post)
}

fn world(blocks: &[(BlockPos, BlockId)]) -> World {
    let mut w = World::new();
    w.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::default());
    for &(p, id) in blocks {
        w.set_block(p, id);
    }
    w
}

#[test]
fn shape_validation() {
    let b = pb([0, 0, 0], [4, 4, 4], [1; 6]);
    assert!(PartsShape::new(vec![], None).is_err());
    assert!(PartsShape::new(vec![b; 33], None).is_err());
    assert!(PartsShape::new(vec![b; 32], None).is_ok());
    assert!(PartsShape::new(vec![pb([4, 0, 0], [4, 4, 4], [1; 6])], None).is_err());
    assert!(PartsShape::new(
        vec![pb([0, 0, 0], [17, 4, 4], [1; 6]) /* 17/16 超出一格 */],
        None
    )
    .is_err());
    let arms = |n| Arms {
        group: 0,
        boxes: std::array::from_fn(|i| if i == 0 { vec![b; n] } else { vec![] }),
    };
    assert!(PartsShape::new(vec![b], Some(arms(8))).is_ok());
    assert!(PartsShape::new(vec![b], Some(arms(9))).is_err());
    assert!(PartsShape::new(
        vec![b],
        Some(Arms {
            group: 32,
            ..arms(1)
        })
    )
    .is_err());
}

#[test]
fn arm_rotation_moves_box_and_end_cap_texture() {
    let arm = pb([10, 6, 6], [16, 10, 10], [90, 91, 92, 93, 94, 95]);
    let at = |f: Face| rotate_arm(&[arm], f)[0];
    assert_eq!(at(Face::PosX), arm);
    let neg = at(Face::NegX);
    assert_eq!((neg.aabb.min, neg.aabb.max), (h([0, 6, 6]), h([6, 10, 10])));
    assert_eq!(neg.textures[1], 90, "端面跟着转到 -X 面");
    let up = at(Face::PosY);
    assert_eq!((up.aabb.min, up.aabb.max), (h([6, 10, 6]), h([10, 16, 10])));
    assert_eq!(up.textures[2], 90);
    let south = at(Face::PosZ);
    assert_eq!(
        (south.aabb.min, south.aabb.max),
        (h([6, 6, 10]), h([10, 10, 16]))
    );
    assert_eq!(south.textures[4], 90);
    let down = at(Face::NegY);
    assert_eq!(
        (down.aabb.min, down.aabb.max),
        (h([6, 0, 6]), h([10, 6, 10]))
    );
    assert_eq!(down.textures[3], 90);
}

#[test]
fn connections_follow_neighbours() {
    let (r, stone, link, post) = registry();
    let c = BlockPos::new(5, 5, 5);
    let w = world(&[
        (c, link),
        (c.offset([1, 0, 0]), link),
        (c.offset([0, 1, 0]), post),
        (c.offset([0, 0, 1]), stone),
    ]);
    // Face::ALL 顺序：+X、-X、+Y、-Y、+Z、-Z。
    assert_eq!(connection_mask(&w, &r, c), 0b000101);
    assert_eq!(
        connection_mask(&w, &r, c.offset([0, 1, 0])),
        0,
        "立柱没有臂"
    );
    let boxes = parts_boxes(&w, &r, c);
    assert_eq!(boxes.len(), 3, "核加两条臂");
    assert!(parts_boxes(&w, &r, c.offset([0, 0, 1])).is_empty());
}

#[test]
fn collision_and_occlusion_use_core_boxes() {
    let (r, _, link, post) = registry();
    assert!(r.is_partial(link) && r.is_partial(post));
    assert_eq!(r.collision_boxes(post).len(), 1);
    assert!(!r.face_occludes(link, Face::PosX));
    assert!(!r.face_occludes(post, Face::PosX), "立柱没顶到格边");
}

#[test]
fn meshing_adds_arm_faces_and_uses_per_face_textures() {
    let (r, _, link, _) = registry();
    let c = BlockPos::new(5, 5, 5);
    let lone = FaceCullMesher.mesh(&world(&[(c, link)]), &r, ChunkPos::new(0, 0, 0));
    assert_eq!(lone.opaque.vertices.len(), 6 * 4, "只有核的六个面");
    assert!(lone.opaque.vertices.iter().all(|v| v.texture == 10));
    let linked = FaceCullMesher.mesh(
        &world(&[(c, link), (c.offset([1, 0, 0]), link)]),
        &r,
        ChunkPos::new(0, 0, 0),
    );
    assert!(
        linked.opaque.vertices.iter().any(|v| v.texture == 90),
        "臂的端面"
    );
    assert!(linked.opaque.vertices.len() > lone.opaque.vertices.len() * 2 - 1);
    // 核的 +X 面被臂的根部盖住，不输出。
    let core_px = linked
        .opaque
        .vertices
        .iter()
        .filter(|v| v.face == 0 && v.texture == 10 && v.pos[0] == 5.625)
        .count();
    assert_eq!(core_px, 0);
    let g = GreedyMesher.mesh(
        &world(&[(c, link), (c.offset([1, 0, 0]), link)]),
        &r,
        ChunkPos::new(0, 0, 0),
    );
    assert!(!g.opaque.is_empty());
}

#[test]
fn rotated_y_turns_boxes_and_textures_north_to_east() {
    let front = [1, 2, 3, 4, 5, 6]; // +X,-X,+Y,-Y,+Z,-Z
    let m = PartsShape::new(vec![pb([2, 0, 0], [6, 8, 4], front)], None).unwrap();
    let e = m.rotated_y(1);
    let b = e.boxes()[0];
    assert_eq!((b.aabb.min, b.aabb.max), (h([12, 0, 2]), h([16, 8, 6])));
    assert_eq!(b.textures[0], 6, "北面（-Z）转到东面（+X）");
    assert_eq!(b.textures[4], 1, "原 +X 面转到 +Z");
    assert_eq!(m.rotated_y(4), m);
    let four: Vec<_> = (0..4).map(|n| m.rotated_y(n)).collect();
    assert_eq!(four.len(), 4);
}

#[test]
fn rotated_y_also_turns_arms() {
    let arm = pb([10, 6, 6], [16, 10, 10], [1; 6]);
    let boxes = Face::ALL.map(|f| rotate_arm(&[arm], f).into_iter().collect::<Vec<_>>());
    let c = PartsShape::new(
        vec![pb([6, 6, 6], [10, 10, 10], [1; 6])],
        Some(Arms { group: 0, boxes }),
    )
    .unwrap();
    let turned = c.rotated_y(1);
    // 朝 +X 的臂转一圈 90° 后成为朝 +Z 的臂。
    let a = turned.arms().unwrap();
    assert_eq!(
        a.boxes[4][0].aabb,
        Aabb::new(h([6, 6, 10]), h([10, 10, 16]))
    );
    assert_eq!(
        a.boxes[0][0].aabb,
        Aabb::new(h([10, 6, 6]), h([16, 10, 10])),
        "原来朝 -Z 的臂转到 +X"
    );
}

#[test]
fn half_unit_panels_are_representable_and_mesh_at_exact_positions() {
    // 1/16 格的半个单位，即 1/32 格，是最小分辨率；0.5/16 厚的面板放在格子左侧。
    let panel = PartBox {
        aabb: Aabb::new([0, 0, 0], [1, 32, 32]),
        textures: [7; 6],
        tilt: Tilt::NONE,
        glow: false,
        flame: false,
    };
    let mut r = Registry::new();
    let id = r
        .register(BlockDef {
            opaque: false,
            shape: Shape::Parts(Arc::new(PartsShape::new(vec![panel], None).unwrap())),
            ..BlockDef::solid("base:panel", 7)
        })
        .unwrap();
    let c = BlockPos::new(3, 3, 3);
    let m = FaceCullMesher.mesh(&world(&[(c, id)]), &r, ChunkPos::new(0, 0, 0));
    assert!(m
        .opaque
        .vertices
        .iter()
        .any(|v| v.pos[0] == 3.0 + 1.0 / 32.0));
    assert_eq!(UNITS, 32);
    assert_eq!(panel.aabb.to_f32().1, [1.0 / 32.0, 1.0, 1.0]);
}

/// 微光不让整个模型自发光：夜里它和周围一样暗；明亮的光源才算自发光。
#[test]
fn a_dim_glow_does_not_make_the_model_self_lit() {
    let mut r = Registry::new();
    let mut parts = |name: &str, emission: u8| {
        r.register(BlockDef {
            opaque: false,
            emission,
            shape: Shape::Parts(Arc::new(
                PartsShape::new(vec![pb([1, 0, 1], [15, 14, 15], [20; 6])], None).unwrap(),
            )),
            ..BlockDef::solid(name, 3)
        })
        .unwrap()
    };
    let (dim, lamp) = (parts("base:dim", 4), parts("base:lamp", 14));
    let c = BlockPos::new(5, 5, 5);
    let lit = |id| {
        let m = FaceCullMesher.mesh(&world(&[(c, id)]), &r, ChunkPos::new(0, 0, 0));
        assert!(!m.opaque.vertices.is_empty());
        m.opaque
            .vertices
            .iter()
            .all(|v| v.flags & FLAG_EMISSIVE != 0)
    };
    assert!(!lit(dim), "发光值 4 的模型按世界光照着色");
    assert!(lit(lamp), "发光值 14 的光源自发光");
}

#[test]
fn a_connector_is_outlined_as_a_core_box_plus_one_box_per_arm() {
    let (r, stone, link, post) = registry();
    let at = BlockPos::new(1, 1, 1);
    let w = world(&[
        (at, link),
        (BlockPos::new(2, 1, 1), link),
        (BlockPos::new(1, 2, 1), post),
    ]);
    let groups = outline_groups(&w, &r, at).unwrap();
    assert_eq!(groups.len(), 3);
    assert_eq!(groups[0], vec![Aabb::new([12; 3], [20; 3])]);
    assert!(groups.iter().all(|g| g.len() == 1));
    // 没有连接臂的形状整个一组；整格不分组。
    assert_eq!(
        outline_groups(&w, &r, BlockPos::new(1, 2, 1))
            .unwrap()
            .len(),
        1
    );
    let w = world(&[(at, stone)]);
    assert_eq!(outline_groups(&w, &r, at), None);
}
