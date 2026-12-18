use mw_world::*;

struct Blocks {
    reg: Registry,
    stone: BlockId,
    machine: BlockId,
    log: BlockId,
    slab: BlockId,
    stairs: BlockId,
}

fn blocks() -> Blocks {
    let mut reg = Registry::new();
    let stone = reg.register(BlockDef::solid("base:stone", 1)).unwrap();
    // 顺序 +x -x +y -y +z -z；-z 面是前面。
    let machine = reg
        .register_stateful(
            BlockDef {
                textures: [1, 2, 3, 4, 5, 6],
                ..BlockDef::solid("base:machine", 1)
            },
            StateKind::Facing6,
        )
        .unwrap();
    let log = reg
        .register_stateful(
            BlockDef {
                textures: [11, 11, 12, 13, 11, 11],
                ..BlockDef::solid("base:log", 11)
            },
            StateKind::Axis,
        )
        .unwrap();
    let slab = reg
        .register_stateful(BlockDef::solid("base:slab", 7), StateKind::Slab)
        .unwrap();
    let stairs = reg
        .register_stateful(BlockDef::solid("base:stairs", 8), StateKind::Stairs)
        .unwrap();
    Blocks {
        reg,
        stone,
        machine,
        log,
        slab,
        stairs,
    }
}

fn place(horizontal: Face, hit_face: Face, hit_y: f32) -> Placement {
    Placement {
        horizontal,
        vertical: None,
        hit_face,
        hit_y,
    }
}

#[test]
fn families_are_registered_as_consecutive_named_variants() {
    let b = blocks();
    assert_eq!(b.reg.lookup("base:machine"), Some(b.machine));
    assert_eq!(
        b.reg.lookup("base:machine:down"),
        Some(BlockId(b.machine.0 + 5))
    );
    assert_eq!(
        b.reg.lookup("base:stairs:top_west"),
        Some(BlockId(b.stairs.0 + 7))
    );
    let st = b.reg.state(BlockId(b.log.0 + 2)).unwrap();
    assert_eq!((st.first, st.kind, st.index), (b.log, StateKind::Axis, 2));
    assert_eq!(b.reg.variant(b.slab, 2), Some(BlockId(b.slab.0 + 2)));
    assert_eq!(b.reg.variant(b.slab, 3), None);
    assert!(b.reg.state(b.stone).is_none());
}

#[test]
fn facing_rotates_the_front_texture() {
    let b = blocks();
    let tex = |i: u8| b.reg.def(BlockId(b.machine.0 + i as u32)).unwrap().textures;
    assert_eq!(tex(0)[5], 6, "默认前面朝北（-z）");
    assert_eq!(tex(1)[0], 6, "朝东时前面在 +x");
    assert_eq!(tex(2)[4], 6);
    assert_eq!(tex(3)[1], 6);
    assert_eq!(tex(4)[2], 6, "朝上");
    assert_eq!(tex(5)[3], 6, "朝下");
    assert_eq!(tex(1)[2], 3, "顶面图案不动");
}

#[test]
fn log_axis_moves_the_end_caps() {
    let b = blocks();
    let tex = |i: u32| b.reg.def(BlockId(b.log.0 + i)).unwrap().textures;
    assert_eq!(tex(0), [11, 11, 12, 13, 11, 11]);
    assert_eq!((tex(1)[0], tex(1)[1], tex(1)[2]), (12, 13, 11));
    assert_eq!((tex(2)[4], tex(2)[5], tex(2)[0]), (12, 13, 11));
}

#[test]
fn placement_picks_variant_from_view_and_click() {
    let b = blocks();
    let r = &b.reg;
    // 面朝南（+z）的玩家放机器，机器前面朝向玩家，即北（-z）。
    assert_eq!(
        r.placement(b.machine, &place(Face::PosZ, Face::PosY, 0.0)),
        b.machine
    );
    assert_eq!(
        r.placement(b.machine, &place(Face::NegZ, Face::PosY, 0.0)),
        BlockId(b.machine.0 + 2)
    );
    let down = Placement {
        vertical: Some(Face::NegY),
        ..place(Face::NegZ, Face::PosY, 0.0)
    };
    assert_eq!(
        r.placement(b.machine, &down),
        BlockId(b.machine.0 + 4),
        "俯视时前面朝上"
    );
    assert_eq!(
        r.placement(b.log, &place(Face::NegZ, Face::PosX, 0.5)),
        BlockId(b.log.0 + 1)
    );
    assert_eq!(
        r.placement(b.log, &place(Face::NegZ, Face::PosY, 0.5)),
        b.log
    );
    assert_eq!(
        r.placement(b.slab, &place(Face::NegZ, Face::PosY, 0.0)),
        b.slab
    );
    assert_eq!(
        r.placement(b.slab, &place(Face::NegZ, Face::NegY, 0.0)),
        BlockId(b.slab.0 + 1)
    );
    assert_eq!(
        r.placement(b.slab, &place(Face::NegZ, Face::PosX, 0.7)),
        BlockId(b.slab.0 + 1)
    );
    assert_eq!(
        r.placement(b.slab, &place(Face::NegZ, Face::PosX, 0.2)),
        b.slab
    );
    // 朝东走的玩家放楼梯，台阶向东升高；点在侧面上半则倒置。
    assert_eq!(
        r.placement(b.stairs, &place(Face::PosX, Face::PosY, 0.0)),
        BlockId(b.stairs.0 + 1)
    );
    assert_eq!(
        r.placement(b.stairs, &place(Face::PosX, Face::PosX, 0.9)),
        BlockId(b.stairs.0 + 5)
    );
    assert_eq!(
        r.placement(b.stone, &place(Face::PosX, Face::PosY, 0.0)),
        b.stone
    );
}

#[test]
fn slabs_merge_into_a_full_cube() {
    let b = blocks();
    let top = BlockId(b.slab.0 + 1);
    assert_eq!(
        merge_slab(&b.reg, b.slab, Face::PosY, b.slab),
        Some(BlockId(b.slab.0 + 2))
    );
    assert_eq!(
        merge_slab(&b.reg, top, Face::NegY, b.slab),
        Some(BlockId(b.slab.0 + 2))
    );
    assert_eq!(merge_slab(&b.reg, b.slab, Face::NegY, b.slab), None);
    assert_eq!(merge_slab(&b.reg, b.stone, Face::PosY, b.slab), None);
    let double = b.reg.def(BlockId(b.slab.0 + 2)).unwrap();
    assert!(double.opaque && double.shape == Shape::Full);
}

#[test]
fn collision_boxes_follow_the_shape() {
    let b = blocks();
    let r = &b.reg;
    assert_eq!(r.collision_boxes(b.stone), &[Aabb::FULL]);
    assert!(r.collision_boxes(AIR).is_empty());
    assert_eq!(
        r.collision_boxes(b.slab),
        &[Aabb::new([0, 0, 0], [32, 16, 32])]
    );
    assert_eq!(
        r.collision_boxes(BlockId(b.slab.0 + 1)),
        &[Aabb::new([0, 16, 0], [32, 32, 32])]
    );
    let stairs_n = r.collision_boxes(b.stairs);
    assert_eq!(stairs_n.len(), 2);
    assert_eq!(
        stairs_n[1],
        Aabb::new([0, 16, 0], [32, 32, 16]),
        "向北升高：后半在北侧（z 小）"
    );
    assert_eq!(
        r.collision_boxes(BlockId(b.stairs.0 + 5))[1],
        Aabb::new([16, 0, 0], [32, 16, 32]),
        "倒置东向"
    );
    assert_eq!(
        Aabb::new([0, 16, 0], [32, 32, 16]).to_f32(),
        ([0.0, 0.5, 0.0], [1.0, 1.0, 0.5])
    );
}

#[test]
fn partial_blocks_only_occlude_their_full_faces() {
    let b = blocks();
    let r = &b.reg;
    assert!(r.face_occludes(b.slab, Face::NegY) && !r.face_occludes(b.slab, Face::PosY));
    assert!(!r.face_occludes(b.slab, Face::PosX));
    assert!(r.face_occludes(BlockId(b.slab.0 + 1), Face::PosY));
    // 楼梯只有底面整面遮挡；侧面由两个盒子拼成，保守地不算整面遮挡。
    assert!(r.face_occludes(b.stairs, Face::NegY) && !r.face_occludes(b.stairs, Face::PosY));
    assert!(!r.face_occludes(b.stairs, Face::PosZ) && !r.face_occludes(b.stairs, Face::NegZ));
    assert!(r.face_occludes(b.stone, Face::PosX));
}
