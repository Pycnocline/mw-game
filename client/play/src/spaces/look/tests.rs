//! 大环的画面跟得上转动和挖放。
use super::*;
use crate::spaces::RingPlan;
use mw_scene::voxel::ChunkMesh;
use mw_world::{BlockDef, BlockPos, AIR};
use std::time::{Duration, Instant};

#[test]
fn the_ring_turns_at_once_and_digging_shows_in_the_same_frame() {
    let mut registry = Registry::new();
    let skin = registry.register(BlockDef::solid("t:skin", 1)).unwrap();
    registry.register(BlockDef::solid(HULL[0], 2)).unwrap();
    let mut host = SpaceHost {
        registry: Some(Arc::new(registry)),
        outlook: crate::spaces::Outlook {
            eye: glam::Vec3::new(0.0, 200.0, 0.0),
            sight: 1000.0,
        },
        ..Default::default()
    };
    let plan = RingPlan {
        center: [0.0, 200.0, 0.0],
        heading: 0.0,
        lap_seconds: 120.0,
        skin: [skin; 3],
    };
    let key = host.build_with(RingShape::legacy(), &plan, 0).unwrap();
    let look = |host: &mut SpaceHost, now_ms: u64| {
        host.now_ms = now_ms;
        let mut out = SpaceDraws::default();
        host.paint_rings(&|t| t as u16, &mut out);
        assert!(out.gone.is_empty());
        out.frames.pop().unwrap()
    };
    let first = look(&mut host, 0);
    assert!(first.cut && first.meshes.is_empty());
    // 建网格期间挖的一格不能丢。
    let dug = BlockPos::new(100, -1, 40);
    host.spaces.get_mut(key).unwrap().set(dug, AIR);
    let mut shown = BTreeMap::new();
    let start = Instant::now();
    let faces = |shown: &BTreeMap<[i32; 3], ChunkMesh>| {
        let all = shown.values().map(|m| m.opaque.indices.len() / 6);
        all.sum::<usize>()
    };
    while faces(&shown) < 480 * 80 + 4 {
        assert!(start.elapsed() < Duration::from_secs(60), "网格一直没建好");
        std::thread::sleep(Duration::from_millis(2));
        let frame = look(&mut host, 30_000);
        assert!(!frame.cut);
        // 四分之一圈以后，环上原来的最低点转到了一侧。
        let low = frame.place.turn * glam::DVec3::NEG_Y;
        assert!(low.y.abs() < 1e-6 && low.x.abs() > 0.99, "{low}");
        shown.extend(
            frame
                .meshes
                .into_iter()
                .map(|m| (m.key.map(|v| i32::try_from(v).unwrap()), m)),
        );
    }
    let next = BlockPos::new(200, -1, 40);
    host.spaces.get_mut(key).unwrap().set(next, AIR);
    let frame = look(&mut host, 30_000);
    shown.extend(
        frame
            .meshes
            .into_iter()
            .map(|m| (m.key.map(|v| i32::try_from(v).unwrap()), m)),
    );
    assert_eq!(faces(&shown), 480 * 80 + 8);

    // 换维度再回来：整座重发，不用等后台重建。
    assert_eq!(host.withdraw(), [SpaceId(key.0)]);
    let back = look(&mut host, 30_000);
    assert!(back.cut);
    let back: BTreeMap<_, _> = back
        .meshes
        .into_iter()
        .map(|m| (m.key.map(|v| i32::try_from(v).unwrap()), m))
        .collect();
    assert_eq!(faces(&back), 480 * 80 + 8);

    // 走远：先换粗的，再整座藏起来，藏着的时候不更新。
    host.outlook.eye.x = 600.0;
    let mut coarse = BTreeMap::new();
    for _ in 0..200 {
        let frame = look(&mut host, 30_000);
        assert!(!frame.hidden);
        coarse.extend(
            frame
                .meshes
                .into_iter()
                .map(|m| (m.key.map(|v| i32::try_from(v).unwrap()), m)),
        );
    }
    assert!((100..480 * 80 / 8).contains(&faces(&coarse)));
    // 独立的环融得晚，过了地形的雾还看得见。
    host.outlook.eye.x = 1200.0;
    assert!(!look(&mut host, 30_000).hidden);
    host.outlook.eye.x = 4200.0;
    let away = look(&mut host, 60_000);
    assert!(away.hidden && away.meshes.is_empty());

    // 拆掉以后从画面上撤走，只撤一次。
    assert_eq!(host.clear_rings(), 1);
    for gone in [1, 0] {
        let mut out = SpaceDraws::default();
        host.paint_rings(&|t| t as u16, &mut out);
        assert_eq!((out.gone.len(), out.frames.len()), (gone, 0));
    }
}
