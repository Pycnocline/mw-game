//! 视野、裁剪、差量与上限的约定。期望值手算。

use mw_camera::*;
use mw_coord::Coord;

const ORIGIN: [Coord; 3] = [0, 0, 0];

fn all(_: [Coord; 3]) -> bool {
    true
}

#[test]
fn the_view_starts_in_front_and_is_capped() {
    let v = Volume::new(ORIGIN, Facing::East, 32);
    assert_eq!(v.size, [32, 32, 16]);
    assert_eq!(v.cells(), 16384);
    assert_eq!(v.position(0), [1, -8, -16]);
    assert_eq!(v.index([32, 7, 15]), Some(16383));
    assert_eq!(v.index([0, 0, 0]), None, "探头自己不在画面里");
    assert_eq!(v.index([33, 0, 0]), None);
    let down = Volume::new(ORIGIN, Facing::Down, 32);
    assert_eq!(down.size, [16, 32, 32]);
    assert_eq!(down.position(0)[1], -1);
    for i in [0, 1, 17, 600, down.cells() - 1] {
        assert_eq!(down.index(down.position(i)), Some(i));
    }
}

#[test]
fn outside_the_claim_is_empty_and_never_read() {
    let volume = Volume::new(ORIGIN, Facing::East, 8);
    let inside = |p: [Coord; 3]| p[0] <= 4;
    let mut publisher = Publisher::default();
    let machine = |x| Machine {
        pos: [x, 0, 0],
        status: 2,
        progress: 500,
        shortfall: 3,
    };
    let scene = Scene {
        machines: vec![machine(3), machine(6)],
        cargo: vec![Cargo {
            pos: [6, 0, 0],
            item: 1,
            count: 1,
        }],
        actors: vec![Actor {
            pos: [6 * 32, 0, 0],
            kind: ActorKind::Player,
        }],
    };
    let frame = publisher.update(
        0,
        volume,
        |p| {
            assert!(p[0] <= 4, "越界格子不该读");
            7
        },
        inside,
        scene,
    );
    let view = frame.view.unwrap();
    // 前 4 层深度、每层 8×8 是方块 7，其余省略。
    assert_eq!(view.blocks, Blocks::Runs(vec![(256, 7)]));
    assert_eq!(view.machines, vec![machine(3)]);
    assert!(view.cargo.is_empty() && view.actors.is_empty());
}

#[test]
fn later_frames_only_carry_changed_cells_and_round_trip() {
    let volume = Volume::new(ORIGIN, Facing::East, 8);
    let mut publisher = Publisher::default();
    let first = publisher.update(0, volume, |_| 1, all, Scene::default());
    assert!(publisher.due(500) && !publisher.due(499));
    let changed = volume.position(10);
    let next = publisher.update(
        500,
        volume,
        |p| if p == changed { 9 } else { 1 },
        all,
        Scene::default(),
    );
    assert_eq!(next.rev, first.rev + 1);
    assert_eq!(
        next.view.as_ref().unwrap().blocks,
        Blocks::Changes(vec![(10, 9)])
    );
    assert!(next.encode().len() < 80);
    for f in [&first, &next, &publisher.key_frame().unwrap()] {
        assert_eq!(&Frame::decode(&f.encode()).unwrap(), f);
    }
    assert!(Frame::decode(&next.encode()[..20]).is_err());
}

#[test]
fn losing_power_gives_a_dark_frame_then_a_fresh_key_frame() {
    let volume = Volume::new(ORIGIN, Facing::North, 8);
    let mut publisher = Publisher::default();
    publisher.update(0, volume, |_| 1, all, Scene::default());
    let dark = publisher.dark(1234);
    assert_eq!((dark.game_ms, dark.view.clone()), (1234, None));
    assert_eq!(Frame::decode(&dark.encode()).unwrap(), dark);
    assert!(publisher.key_frame().is_none());
    let back = publisher.update(2000, volume, |_| 1, all, Scene::default());
    assert!(matches!(back.view.unwrap().blocks, Blocks::Runs(_)));
}

#[test]
fn a_frame_never_exceeds_the_cap_and_drops_the_far_part() {
    let volume = Volume::new(ORIGIN, Facing::East, 32);
    let mut publisher = Publisher::default();
    let scene = Scene {
        machines: (0..volume.cells())
            .map(|i| Machine {
                pos: volume.position(i),
                status: 0,
                progress: 0,
                shortfall: 0,
            })
            .collect(),
        ..Scene::default()
    };
    // 相邻格方块不同，连续段压不动。
    let block = |p: [Coord; 3]| 1 + ((p[0] + p[1] + p[2]).rem_euclid(2)) as u16;
    let frame = publisher.update(0, volume, block, all, scene.clone());
    assert!(frame.truncated);
    assert!(frame.encode().len() <= MAX_FRAME_BYTES);
    assert_eq!(frame.view.unwrap().machines[0].pos, volume.position(0));
    // 方块全换也只能发首帧格式，仍在上限内。
    let next = publisher.update(500, volume, |p| block(p) + 2, all, scene);
    assert!(next.encode().len() <= MAX_FRAME_BYTES);
}
