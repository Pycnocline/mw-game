//! 离原点很远时，走路、跳跃、贴墙和指方块要和原点处一样（Issue #2472）。
//!
//! 格子坐标目前是 `i32`，所以最远只能测到二十亿格左右。

use glam::{DVec3, IVec3, Vec3};
use mw_player::testing::GridView;
use mw_player::{raycast, Body, MoveInput, PlayerConfig};

const DT: f32 = 1.0 / 120.0;
/// 各处允许与原点相差的格数。
const SAME: f64 = 1e-4;
const FAR: [i32; 7] = [
    500_000,
    -500_000,
    4_000_000,
    16_000_000,
    100_000_000,
    2_000_000_000,
    -2_000_000_000,
];

/// 站在 `(off, 0, off)` 附近的地面上，按 `i` 走 `secs` 秒，返回相对起点的位移。
fn moved(w: &GridView, off: i32, yaw: f32, i: MoveInput, secs: f32) -> DVec3 {
    let c = PlayerConfig::default();
    let start = DVec3::new(f64::from(off) + 0.5, 0.0, f64::from(off) + 0.5);
    let mut b = Body::new(start, &c);
    for _ in 0..(secs / DT).round() as u32 {
        b.step(w, &c, yaw, &i, DT);
    }
    b.pos - start
}

/// 按一下跳，返回最高离地多少格。
fn jump_height(off: i32) -> f64 {
    let (w, c) = (GridView::flat(), PlayerConfig::default());
    let at = DVec3::new(f64::from(off) + 0.5, 0.0, f64::from(off) + 0.5);
    let mut b = Body::new(at, &c);
    for _ in 0..12 {
        b.step(&w, &c, 0.0, &MoveInput::default(), DT);
    }
    let jump = MoveInput {
        jump: true,
        ..Default::default()
    };
    b.step(&w, &c, 0.0, &jump, DT);
    let mut top = b.pos.y;
    for _ in 0..120 {
        b.step(&w, &c, 0.0, &MoveInput::default(), DT);
        top = top.max(b.pos.y);
    }
    top
}

/// 起点前方第三格立一面横墙。
fn walled(off: i32) -> GridView {
    let mut w = GridView::flat();
    for x in -8..=8 {
        for y in 0..3 {
            w.block(off + x, y, off - 3);
        }
    }
    w
}

#[test]
fn walking_matches_the_origin() {
    let w = GridView::flat();
    let forward = MoveInput {
        forward: 1.0,
        ..Default::default()
    };
    for yaw in [0.0, 0.7, 2.4] {
        let near = moved(&w, 0, yaw, forward, 1.0);
        assert!(near.length() > 3.0, "原点处没走起来：{near:?}");
        for off in FAR {
            let far = moved(&w, off, yaw, forward, 1.0);
            assert!(far.distance(near) < SAME, "{off}: {far:?} vs {near:?}");
        }
    }
}

#[test]
fn jumping_matches_the_origin() {
    let near = jump_height(0);
    assert!(near > 1.0, "原点处没跳起来：{near}");
    for off in FAR {
        let far = jump_height(off);
        assert!((far - near).abs() < SAME, "{off}: {far} vs {near}");
    }
}

#[test]
fn sliding_along_a_wall_matches_the_origin() {
    let slanted = MoveInput {
        forward: 1.0,
        right: 0.5,
        ..Default::default()
    };
    let near = moved(&walled(0), 0, 0.0, slanted, 1.0);
    // 墙的近面在起点前 2.5 格，身体半径把人挡在它之前。
    assert!((-2.5..-1.5).contains(&near.z), "{near:?}");
    for off in FAR {
        let far = moved(&walled(off), off, 0.0, slanted, 1.0);
        assert!(far.distance(near) < SAME, "{off}: {far:?} vs {near:?}");
    }
}

#[test]
fn aiming_picks_the_same_block_and_face() {
    let pick = |off: i32| {
        let eye = DVec3::new(f64::from(off) + 0.5, 1.62, f64::from(off) + 0.5);
        let dir = Vec3::new(0.05, -0.2, -1.0).normalize();
        let hit = raycast(&walled(off), eye, dir, 6.0).expect("应当指到墙");
        (hit.cell - IVec3::new(off, 0, off), hit.normal, hit.distance)
    };
    let near = pick(0);
    for off in FAR {
        let far = pick(off);
        assert_eq!((far.0, far.1), (near.0, near.1), "{off}");
        assert!(
            (far.2 - near.2).abs() < 1e-4,
            "{off}: {} vs {}",
            far.2,
            near.2
        );
    }
}
