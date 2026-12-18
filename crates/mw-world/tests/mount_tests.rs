use mw_world::*;

fn registry() -> (Registry, BlockId) {
    let mut r = Registry::new();
    r.register(BlockDef::solid("base:stone", 1)).unwrap();
    let torch = BlockDef {
        solid: false,
        opaque: false,
        needs_support: true,
        ..BlockDef::solid("base:torch_north", 2)
    };
    let first = r.register_stateful(torch, StateKind::Mounted).unwrap();
    (r, first)
}

fn place(hit_face: Face, horizontal: Face) -> Placement {
    Placement {
        horizontal,
        vertical: None,
        hit_face,
        hit_y: 0.5,
    }
}

#[test]
fn the_family_has_five_variants_with_pack_friendly_names() {
    let (r, first) = registry();
    let names: Vec<_> = (0..5)
        .map(|i| r.def(BlockId(first.0 + i)).unwrap().name.clone())
        .collect();
    assert_eq!(
        names,
        [
            "base:torch_north",
            "base:torch_east",
            "base:torch_south",
            "base:torch_west",
            "base:torch_floor"
        ]
    );
    assert!(names.iter().all(|n| n.matches(':').count() == 1));
}

#[test]
fn clicking_a_side_hangs_the_torch_on_that_block_and_the_top_stands_it() {
    let (r, first) = registry();
    let v = |face, look| r.placement(first, &place(face, look)).0 - first.0;
    // 点在方块的东面：火把在它东边，靠着它，也就是靠着西侧（变体 3）。
    assert_eq!(v(Face::PosX, Face::NegZ), 3);
    assert_eq!(v(Face::NegX, Face::NegZ), 1);
    assert_eq!(v(Face::PosZ, Face::NegZ), 0);
    assert_eq!(v(Face::NegZ, Face::NegZ), 2);
    assert_eq!(v(Face::PosY, Face::PosX), 4);
    // 点在天花板上：贴玩家面对的那面墙。
    assert_eq!(v(Face::NegY, Face::PosX), 1);
}

#[test]
fn each_variant_leans_on_its_own_side() {
    let (r, first) = registry();
    let at = |i| support_face(&r, BlockId(first.0 + i));
    assert_eq!(
        [at(0), at(1), at(2), at(3), at(4)],
        [Face::NegZ, Face::PosX, Face::PosZ, Face::NegX, Face::NegY]
    );
    assert_eq!(support_face(&r, BlockId(1)), Face::NegY, "别的方块靠下方");
}

fn world(r: &Registry) -> (World, BlockId) {
    let stone = r.lookup("base:stone").unwrap();
    let mut w = World::new();
    w.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::default());
    for z in 0..16 {
        for x in 0..16 {
            w.set_block(BlockPos::new(x, 3, z), stone);
        }
    }
    w.drain_events();
    (w, stone)
}

#[test]
fn a_wall_torch_drops_when_its_wall_is_dug_and_not_when_the_floor_is() {
    let (r, first) = registry();
    let (mut w, stone) = world(&r);
    let (wall, torch) = (BlockPos::new(5, 4, 5), BlockPos::new(6, 4, 5));
    let east_wall = BlockId(first.0 + 3); // 靠西侧：支撑在 -x
    w.set_block(wall, stone);
    assert!(can_stand(&w, &r, torch, east_wall));
    assert!(
        !can_stand(&w, &r, torch, BlockId(first.0 + 1)),
        "东侧是空气"
    );
    w.set_block(torch, east_wall);
    let mut s = Support::new();
    s.observe(&w.drain_events());
    assert!(s.step(&mut w, &r, 64).is_empty());
    // 挖地面不影响贴墙的火把，挖墙会让它掉。
    w.set_block(BlockPos::new(6, 3, 5), AIR);
    s.observe(&w.drain_events());
    assert!(s.step(&mut w, &r, 64).is_empty());
    w.set_block(wall, AIR);
    s.observe(&w.drain_events());
    let broke = s.step(&mut w, &r, 64);
    assert_eq!(
        broke,
        vec![Broke {
            at: torch,
            block: east_wall
        }]
    );
}

#[test]
fn a_standing_torch_needs_the_block_below() {
    let (r, first) = registry();
    let (w, _) = world(&r);
    let floor = BlockId(first.0 + 4);
    assert!(can_stand(&w, &r, BlockPos::new(2, 4, 2), floor));
    assert!(!can_stand(&w, &r, BlockPos::new(2, 6, 2), floor));
}

#[test]
fn an_old_save_with_the_single_torch_reads_back_as_a_standing_torch() {
    let (r, first) = registry();
    let old = NameTable::from_names(vec![
        String::new(),
        "base:stone".into(),
        "base:torch".into(),
    ]);
    let remap = old.remap_to(&r);
    assert!(remap.missing().is_empty());
    assert_eq!(
        remap.apply(BlockId(2)),
        BlockId(first.0 + 4),
        "旧火把立在地上"
    );
}
