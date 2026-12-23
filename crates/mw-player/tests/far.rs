//! 离原点很远时，走路、跳跃、贴墙和指方块要和原点处一样（Issue #2472）。
//!
//! 默认坐标 32 位，最远测到二十亿格；打开 `mw-coord/wide` 后一直测到 999 亿格。

use glam::{DVec3, Vec3};
use mw_coord::{from_i64, Coord};
use mw_player::testing::GridView;
use mw_player::CellVec;
use mw_player::{raycast, Body, MoveInput, PlayerConfig};

const DT: f32 = 1.0 / 120.0;
const NEAR_LIMIT: [Coord; 7] = [
    500_000,
    -500_000,
    4_000_000,
    16_000_000,
    100_000_000,
    2_000_000_000,
    -2_000_000_000,
];

/// 要测的远处：32 位装得下的固定几处，再加当前宽度装得下的 2^31 两侧和 999 亿。
fn far() -> impl Iterator<Item = Coord> {
    let past = [
        (1 << 31) + 4096,
        -(1 << 31) - 4096,
        99_900_000_000,
        -99_900_000_000,
    ];
    let past = past.into_iter().filter_map(from_i64);
    NEAR_LIMIT.into_iter().chain(past)
}

/// `off` 处一秒内允许与原点相差的格数：越远，双精度每步舍入越大，按 120 步全朝一边算。
fn same(off: Coord) -> f64 {
    1e-4 + (off as f64).abs() * f64::EPSILON * 120.0
}

/// 站在 `(off, 0, off)` 附近的地面上，按 `i` 走 `secs` 秒，返回相对起点的位移。
fn moved(w: &GridView, off: Coord, yaw: f32, i: MoveInput, secs: f32) -> DVec3 {
    let c = PlayerConfig::default();
    let start = DVec3::new(off as f64 + 0.5, 0.0, off as f64 + 0.5);
    let mut b = Body::new(start, &c);
    for _ in 0..(secs / DT).round() as u32 {
        b.step(w, &c, yaw, &i, DT);
    }
    b.pos - start
}

/// 按一下跳，返回最高离地多少格。
fn jump_height(off: Coord) -> f64 {
    let (w, c) = (GridView::flat(), PlayerConfig::default());
    let at = DVec3::new(off as f64 + 0.5, 0.0, off as f64 + 0.5);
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
fn walled(off: Coord) -> GridView {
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
        for off in far() {
            let there = moved(&w, off, yaw, forward, 1.0);
            assert!(
                there.distance(near) < same(off),
                "{off}: {there:?} vs {near:?}"
            );
        }
    }
}

#[test]
fn jumping_matches_the_origin() {
    let near = jump_height(0);
    assert!(near > 1.0, "原点处没跳起来：{near}");
    for off in far() {
        let there = jump_height(off);
        assert!((there - near).abs() < same(off), "{off}: {there} vs {near}");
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
    for off in far() {
        let there = moved(&walled(off), off, 0.0, slanted, 1.0);
        assert!(
            there.distance(near) < same(off),
            "{off}: {there:?} vs {near:?}"
        );
    }
}

#[test]
fn aiming_picks_the_same_block_and_face() {
    let pick = |off: Coord| {
        let eye = DVec3::new(off as f64 + 0.5, 1.62, off as f64 + 0.5);
        let dir = Vec3::new(0.05, -0.2, -1.0).normalize();
        let hit = raycast(&walled(off), eye, dir, 6.0).expect("应当指到墙");
        (
            hit.cell - CellVec::new(off, 0, off),
            hit.normal,
            hit.distance,
        )
    };
    let near = pick(0);
    for off in far() {
        let there = pick(off);
        assert_eq!((there.0, there.1), (near.0, near.1), "{off}");
        assert!(
            (there.2 - near.2).abs() < 1e-4,
            "{off}: {} vs {}",
            there.2,
            near.2
        );
    }
}
