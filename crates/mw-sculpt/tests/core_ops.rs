//! 基础选区、方向、模式、遮罩与编辑规划集成测试。

use mw_sculpt::{
    contract, expand, inset, outset, resolve_block, shift, Direction, Mask, Pattern, Region,
    SculptSession, SculptWorld, WorldAdapter,
};
use mw_world::{
    coord, BlockAccess, BlockDef, BlockId, BlockPos, Chunk, ChunkPos, Registry, World, AIR,
};

struct TestWorld {
    reg: Registry,
    world: World,
    stone: BlockId,
    dirt: BlockId,
    grass: BlockId,
    cobble: BlockId,
    glass: BlockId,
}

impl TestWorld {
    fn new(chunks: &[(i32, i32, i32)]) -> Self {
        let mut reg = Registry::new();
        let stone = reg.register(BlockDef::solid("base:stone", 1)).unwrap();
        let dirt = reg.register(BlockDef::solid("base:dirt", 2)).unwrap();
        let grass = reg.register(BlockDef::solid("base:grass", 3)).unwrap();
        let cobble = reg
            .register(BlockDef::solid("base:cobblestone", 4))
            .unwrap();
        let glass = reg
            .register(BlockDef {
                opaque: false,
                translucent: true,
                ..BlockDef::solid("base:glass", 5)
            })
            .unwrap();
        let mut world = World::new();
        for &(x, y, z) in chunks {
            world.insert_chunk(
                ChunkPos::new(coord(x), coord(y), coord(z)),
                Chunk::filled(AIR),
            );
        }
        Self {
            reg,
            world,
            stone,
            dirt,
            grass,
            cobble,
            glass,
        }
    }
}

#[test]
fn region_and_direction_conventions() {
    let r = Region::from_corners(BlockPos::new(3, 5, -2), BlockPos::new(1, 2, 0));
    assert_eq!(r.min, BlockPos::new(1, 2, -2));
    assert_eq!(r.max, BlockPos::new(3, 5, 0));
    assert_eq!(r.size(), [3, 4, 3]);
    assert_eq!(r.volume(), 36);
    assert!(r.contains(BlockPos::new(2, 3, -1)));
    assert!(!r.contains(BlockPos::new(4, 3, -1)));
    assert_eq!(r.iter_cells().count(), 36);

    assert_eq!(Direction::from_yaw_pitch(0.0, 0.0), Direction::North);
    assert_eq!(
        Direction::from_yaw_pitch(90f32.to_radians(), 0.0),
        Direction::East
    );
    assert_eq!(
        Direction::from_yaw_pitch(180f32.to_radians(), 0.0),
        Direction::South
    );
    assert_eq!(
        Direction::from_yaw_pitch(-90f32.to_radians(), 0.0),
        Direction::West
    );
    assert_eq!(
        Direction::from_yaw_pitch(0.0, 75f32.to_radians()),
        Direction::Up
    );
    assert_eq!(
        Direction::from_yaw_pitch(0.0, -75f32.to_radians()),
        Direction::Down
    );

    assert_eq!(Direction::parse("n"), Some(Direction::North));
    assert_eq!(Direction::parse("北"), Some(Direction::North));
    assert_eq!(Direction::parse("EAST"), Some(Direction::East));
    assert_eq!(Direction::parse("下"), Some(Direction::Down));
    assert_eq!(Direction::parse("invalid"), None);
}

#[test]
fn region_transforms_handle_negative_and_over_contract() {
    let a = BlockPos::new(2, 4, 6);
    let b = BlockPos::new(6, 8, 10);
    assert_eq!(
        expand(a, b, 3, Direction::North),
        (BlockPos::new(2, 4, 3), BlockPos::new(6, 8, 10))
    );
    assert_eq!(
        expand(a, b, -100, Direction::East),
        (BlockPos::new(2, 4, 6), BlockPos::new(2, 8, 10))
    );
    assert_eq!(
        contract(a, b, 2, Direction::Up),
        (BlockPos::new(2, 6, 6), BlockPos::new(6, 8, 10))
    );
    assert_eq!(
        contract(a, b, 100, Direction::South),
        (BlockPos::new(2, 4, 10), BlockPos::new(6, 8, 10))
    );
    assert_eq!(
        shift(a, b, 5, Direction::West),
        (BlockPos::new(-3, 4, 6), BlockPos::new(1, 8, 10))
    );
    assert_eq!(
        inset(a, b, 1, true),
        (BlockPos::new(3, 4, 7), BlockPos::new(5, 8, 9))
    );
    assert_eq!(
        inset(a, b, 50, false),
        (BlockPos::new(4, 6, 8), BlockPos::new(4, 6, 8))
    );
    assert_eq!(
        outset(a, b, 2, false),
        (BlockPos::new(0, 2, 4), BlockPos::new(8, 10, 12))
    );
    assert_eq!(outset(a, b, -1, true), inset(a, b, 1, true));
}

#[test]
fn pattern_and_mask_parse_and_determinism() {
    let tw = TestWorld::new(&[]);
    assert_eq!(resolve_block(&tw.reg, "air"), Some(AIR));
    assert_eq!(resolve_block(&tw.reg, "stone"), Some(tw.stone));
    assert_eq!(resolve_block(&tw.reg, "base:dirt"), Some(tw.dirt));
    assert_eq!(resolve_block(&tw.reg, "unknown"), None);

    let p = Pattern::parse(&tw.reg, "70%stone,30%cobblestone").unwrap();
    let eq_p = Pattern::parse(&tw.reg, "stone,dirt").unwrap();
    assert_eq!(eq_p.total_weight(), 2);

    assert!(Pattern::parse(&tw.reg, "").is_err());
    assert!(Pattern::parse(&tw.reg, "0%stone").is_err());
    assert!(Pattern::parse(&tw.reg, "-5%stone").is_err());
    assert!(Pattern::parse(&tw.reg, "10%nope").is_err());

    let mut stone_hits = 0usize;
    for z in 0..20 {
        for x in 0..20 {
            let pos = BlockPos::new(x, 0, z);
            let a = p.pick(pos);
            let b = p.pick(pos);
            assert_eq!(a, b);
            if a == tw.stone {
                stone_hits += 1;
            }
        }
    }
    assert!(stone_hits > 200 && stone_hits < 360);

    assert_eq!(Mask::parse(&tw.reg, "*").unwrap(), Mask::Any);
    assert_eq!(Mask::parse(&tw.reg, "any").unwrap(), Mask::Any);
    assert_eq!(Mask::parse(&tw.reg, "!air").unwrap(), Mask::NonAir);
    let only = Mask::parse(&tw.reg, "dirt,grass").unwrap();
    assert!(only.matches(tw.dirt));
    assert!(only.matches(tw.grass));
    assert!(!only.matches(tw.stone));
    let not_m = Mask::parse(&tw.reg, "!stone,dirt").unwrap();
    assert!(!not_m.matches(tw.stone));
    assert!(not_m.matches(tw.glass));
    assert!(Mask::parse(&tw.reg, "!").is_err());
}

#[test]
fn set_replace_walls_faces_and_distr() {
    let mut tw = TestWorld::new(&[(0, 0, 0)]);
    let mut s = SculptSession::new();
    s.set_pos1(BlockPos::new(0, 0, 0));
    s.set_pos2(BlockPos::new(4, 3, 4));
    let stone_p = Pattern::single(tw.stone);
    let dirt_p = Pattern::single(tw.dirt);

    {
        let mut ad = WorldAdapter::new(&mut tw.world, &tw.reg);
        let sum = s.exec_faces(&mut ad, &stone_p).unwrap();
        // 5*4*5 - 3*2*3 = 100 - 18 = 82
        assert_eq!(sum.changed, 82);
        assert_eq!(tw.world.block(BlockPos::new(2, 1, 2)), Some(AIR));
    }
    {
        let mut ad = WorldAdapter::new(&mut tw.world, &tw.reg);
        let mask = Mask::Only(vec![tw.stone]);
        let sum = s.exec_replace(&mut ad, &mask, &dirt_p).unwrap();
        assert_eq!(sum.changed, 82);
        let dist = s.distr(&ad).unwrap();
        assert_eq!(dist, vec![(tw.dirt, 82), (AIR, 18)]);
    }
    {
        let mut ad = WorldAdapter::new(&mut tw.world, &tw.reg);
        s.exec_set(&mut ad, &Pattern::single(AIR)).unwrap();
        let sum = s.exec_walls(&mut ad, &stone_p).unwrap();
        // perimeter 16 * height 4 = 64
        assert_eq!(sum.changed, 64);
        assert_eq!(ad.block(BlockPos::new(2, 0, 2)), Some(AIR));
        assert_eq!(ad.block(BlockPos::new(2, 3, 2)), Some(AIR));
    }
}

#[test]
fn hollow_overlay_line_stack_and_move() {
    let mut tw = TestWorld::new(&[(0, 0, 0), (1, 0, 0)]);
    let mut s = SculptSession::new();
    s.set_pos1(BlockPos::new(0, 0, 0));
    s.set_pos2(BlockPos::new(4, 4, 4));
    let mut ad = WorldAdapter::new(&mut tw.world, &tw.reg);

    s.exec_set(&mut ad, &Pattern::single(tw.stone)).unwrap();
    let h = s.exec_hollow(&mut ad, 1, AIR).unwrap();
    assert_eq!(h.changed, 27);
    assert_eq!(ad.block(BlockPos::new(2, 2, 2)), Some(AIR));
    assert_eq!(ad.block(BlockPos::new(0, 2, 2)), Some(tw.stone));

    let ov = s.exec_overlay(&mut ad, &Pattern::single(tw.grass)).unwrap();
    assert_eq!(ov.changed, 25);
    assert_eq!(ad.block(BlockPos::new(2, 5, 2)), Some(tw.grass));

    s.set_pos1(BlockPos::new(8, 0, 0));
    s.set_pos2(BlockPos::new(12, 3, 2));
    let line = s.exec_line(&mut ad, &Pattern::single(tw.cobble)).unwrap();
    assert_eq!(line.changed, 5);
    assert_eq!(ad.block(BlockPos::new(8, 0, 0)), Some(tw.cobble));
    assert_eq!(ad.block(BlockPos::new(12, 3, 2)), Some(tw.cobble));

    s.set_pos1(BlockPos::new(0, 0, 8));
    s.set_pos2(BlockPos::new(1, 0, 8));
    s.exec_set(&mut ad, &Pattern::single(tw.dirt)).unwrap();
    let st = s.exec_stack(&mut ad, 3, Direction::East).unwrap();
    assert_eq!(st.changed, 6);
    assert_eq!(ad.block(BlockPos::new(7, 0, 8)), Some(tw.dirt));

    let mv = s.exec_move(&mut ad, 1, Direction::East).unwrap();
    assert!(mv.changed > 0);
    assert_eq!(ad.block(BlockPos::new(0, 0, 8)), Some(AIR));
    assert_eq!(ad.block(BlockPos::new(1, 0, 8)), Some(tw.dirt));
    assert_eq!(ad.block(BlockPos::new(2, 0, 8)), Some(tw.dirt));
    assert_eq!(s.pos1(), Some(BlockPos::new(1, 0, 8)));
    assert_eq!(s.pos2(), Some(BlockPos::new(2, 0, 8)));
}
