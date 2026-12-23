//! 几何图形、地形雕刻（平滑、自然化、排液）与笔刷集成测试。

use mw_sculpt::{
    plan_smooth, BrushKind, Pattern, SculptError, SculptSession, SculptWorld, WorldAdapter,
    MAX_RADIUS, MAX_SMOOTH_ITERATIONS,
};
use mw_world::{coord, BlockDef, BlockId, BlockPos, Chunk, ChunkPos, Registry, World, AIR};

struct TestWorld {
    reg: Registry,
    world: World,
    stone: BlockId,
    dirt: BlockId,
    grass: BlockId,
    water: BlockId,
}

impl TestWorld {
    fn new(chunks: &[(i32, i32, i32)]) -> Self {
        let mut reg = Registry::new();
        let stone = reg.register(BlockDef::solid("base:stone", 1)).unwrap();
        let dirt = reg.register(BlockDef::solid("base:dirt", 2)).unwrap();
        let grass = reg.register(BlockDef::solid("base:grass", 3)).unwrap();
        let water = reg
            .register(BlockDef {
                solid: false,
                opaque: false,
                liquid: true,
                translucent: true,
                ..BlockDef::solid("base:water", 4)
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
            water,
        }
    }
}

#[test]
fn sphere_cylinder_and_pyramid_solid_and_hollow() {
    let mut tw = TestWorld::new(&[(0, 0, 0), (0, -1, 0), (-1, 0, 0), (-1, -1, 0)]);
    let mut s = SculptSession::new();
    let p = Pattern::single(tw.stone);
    let mut ad = WorldAdapter::new(&mut tw.world, &tw.reg);

    let center = BlockPos::new(8, 8, 8);
    let solid = s.exec_sphere(&mut ad, center, 3, 3, 3, false, &p).unwrap();
    assert!(solid.changed > 0);
    assert_eq!(ad.block(center), Some(tw.stone));
    s.exec_undo(&mut ad, 1).unwrap();

    let hollow = s.exec_sphere(&mut ad, center, 3, 3, 3, true, &p).unwrap();
    assert!(hollow.changed < solid.changed);
    assert_eq!(ad.block(center), Some(AIR));
    assert_eq!(ad.block(center.offset([3, 0, 0])), Some(tw.stone));
    s.exec_undo(&mut ad, 1).unwrap();

    let cyl = s
        .exec_cyl(&mut ad, BlockPos::new(8, 0, 8), 3, 3, 4, true, &p)
        .unwrap();
    assert!(cyl.changed > 0);
    assert_eq!(ad.block(BlockPos::new(8, 2, 8)), Some(AIR));
    assert_eq!(ad.block(BlockPos::new(11, 3, 8)), Some(tw.stone));
    s.exec_undo(&mut ad, 1).unwrap();

    let pyr = s
        .exec_pyramid(&mut ad, BlockPos::new(8, 0, 8), 4, true, &p)
        .unwrap();
    assert!(pyr.changed > 0);
    assert_eq!(ad.block(BlockPos::new(8, 0, 8)), Some(AIR));
    assert_eq!(ad.block(BlockPos::new(8, 3, 8)), Some(tw.stone));
    assert_eq!(ad.block(BlockPos::new(5, 0, 5)), Some(tw.stone));
}

#[test]
fn smooth_naturalize_and_drain() {
    let mut tw = TestWorld::new(&[(0, 0, 0)]);
    // 构造 7x7 平台，中心有一个尖峰，测试平滑降低尖峰
    for z in 0..7 {
        for x in 0..7 {
            let h = if (x, z) == (3, 3) { 8 } else { 2 };
            for y in 0..=h {
                tw.world.set_block(BlockPos::new(x, y, z), tw.stone);
            }
            tw.world.set_block(BlockPos::new(x, h, z), tw.grass);
        }
    }
    let mut s = SculptSession::new();
    s.set_pos1(BlockPos::new(0, 0, 0));
    s.set_pos2(BlockPos::new(6, 10, 6));
    let mut ad = WorldAdapter::new(&mut tw.world, &tw.reg);

    let sm = s.exec_smooth(&mut ad, 2).unwrap();
    assert!(sm.changed > 0);
    // 尖峰应明显下降并保留顶层草方块
    assert_eq!(ad.block(BlockPos::new(3, 8, 3)), Some(AIR));
    let mut peak_y = 0;
    for y in (0..=8).rev() {
        if ad.block(BlockPos::new(3, y, 3)) != Some(AIR) {
            peak_y = y;
            break;
        }
    }
    assert!((2..8).contains(&peak_y));
    assert_eq!(ad.block(BlockPos::new(3, peak_y, 3)), Some(tw.grass));

    // 自然化：顶层草、下 3 层土、更深处石
    s.set_pos1(BlockPos::new(10, 0, 10));
    s.set_pos2(BlockPos::new(10, 6, 10));
    s.exec_set(&mut ad, &Pattern::single(tw.stone)).unwrap();
    s.exec_naturalize(&mut ad, tw.grass, tw.dirt, tw.stone)
        .unwrap();
    assert_eq!(ad.block(BlockPos::new(10, 6, 10)), Some(tw.grass));
    assert_eq!(ad.block(BlockPos::new(10, 5, 10)), Some(tw.dirt));
    assert_eq!(ad.block(BlockPos::new(10, 3, 10)), Some(tw.dirt));
    assert_eq!(ad.block(BlockPos::new(10, 2, 10)), Some(tw.stone));

    // 排液：清除半径 2 内的水，保留更远处的液体
    let c = BlockPos::new(5, 12, 5);
    let inside = c.offset([1, 0, 1]);
    let outside = c.offset([3, 0, 0]);
    for p in [c, inside, outside] {
        ad.apply_batch(&[(p, tw.water)]);
    }
    let dr = s.exec_drain(&mut ad, c, 2).unwrap();
    assert_eq!(dr.changed, 2);
    assert_eq!(ad.block(c), Some(AIR));
    assert_eq!(ad.block(inside), Some(AIR));
    assert_eq!(ad.block(outside), Some(tw.water));
}

#[test]
fn brush_execution_modes() {
    let mut tw = TestWorld::new(&[(0, 0, 0)]);
    let mut s = SculptSession::new();
    let mut ad = WorldAdapter::new(&mut tw.world, &tw.reg);

    assert!(s.exec_brush(&mut ad, BlockPos::new(5, 5, 5)).is_err());

    s.set_brush(Some(BrushKind::Sphere {
        pattern: Pattern::single(tw.stone),
        radius: 2,
    }));
    let b1 = s.exec_brush(&mut ad, BlockPos::new(5, 5, 5)).unwrap();
    assert!(b1.changed > 0);
    assert_eq!(ad.block(BlockPos::new(5, 5, 5)), Some(tw.stone));

    s.set_brush(Some(BrushKind::Cylinder {
        pattern: Pattern::single(tw.dirt),
        radius: 1,
        height: 3,
    }));
    let b2 = s.exec_brush(&mut ad, BlockPos::new(10, 0, 10)).unwrap();
    assert!(b2.changed > 0);
    assert_eq!(ad.block(BlockPos::new(10, 2, 10)), Some(tw.dirt));

    s.set_brush(Some(BrushKind::Smooth {
        radius: 2,
        iterations: 1,
    }));
    ad.apply_batch(&[(BlockPos::new(10, 4, 10), tw.dirt)]);
    let b3 = s.exec_brush(&mut ad, BlockPos::new(10, 2, 10)).unwrap();
    assert!(b3.changed > 0);

    for bad_radius in [MAX_RADIUS + 1, u32::MAX] {
        s.set_brush(Some(BrushKind::Smooth {
            radius: bad_radius,
            iterations: 1,
        }));
        assert!(matches!(
            s.exec_brush(&mut ad, BlockPos::new(10, 2, 10)),
            Err(SculptError::InvalidParam(_))
        ));
    }
}

#[test]
fn smooth_iterations_upper_bound_is_enforced() {
    let mut tw = TestWorld::new(&[(0, 0, 0)]);
    for z in 0..5 {
        for x in 0..5 {
            let h = if (x, z) == (2, 2) { 6 } else { 2 };
            for y in 0..=h {
                tw.world.set_block(BlockPos::new(x, y, z), tw.stone);
            }
        }
    }
    let region = mw_sculpt::Region::from_corners(BlockPos::new(0, 0, 0), BlockPos::new(4, 8, 4));
    let mut s = SculptSession::new();
    s.set_pos1(region.min);
    s.set_pos2(region.max);
    let mut ad = WorldAdapter::new(&mut tw.world, &tw.reg);

    assert!(plan_smooth(&ad, region, 0).unwrap().is_empty());
    assert!(plan_smooth(&ad, region, MAX_SMOOTH_ITERATIONS).is_ok());
    for bad in [MAX_SMOOTH_ITERATIONS + 1, u32::MAX] {
        assert!(matches!(
            plan_smooth(&ad, region, bad),
            Err(SculptError::InvalidParam(_))
        ));
        assert!(matches!(
            s.exec_smooth(&mut ad, bad),
            Err(SculptError::InvalidParam(_))
        ));
        s.set_brush(Some(BrushKind::Smooth {
            radius: 2,
            iterations: bad,
        }));
        assert!(matches!(
            s.exec_brush(&mut ad, BlockPos::new(2, 2, 2)),
            Err(SculptError::InvalidParam(_))
        ));
    }
    assert!(s.exec_smooth(&mut ad, MAX_SMOOTH_ITERATIONS).is_ok());
    s.set_brush(Some(BrushKind::Smooth {
        radius: 2,
        iterations: MAX_SMOOTH_ITERATIONS,
    }));
    assert!(s.exec_brush(&mut ad, BlockPos::new(2, 2, 2)).is_ok());
}
