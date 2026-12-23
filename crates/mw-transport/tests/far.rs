//! 离原点很远时，船和坐骑开起来要和原点处一样（Issue #2472、#2474）。

use glam::DVec3;
use mw_coord::{from_i64, Coord};
use mw_player::testing::GridView;
use mw_player::CellVec;
use mw_transport::{Boat, BoatDrive, BoatParams, Mount, MountDrive, MountParams};

const FAR: [i64; 9] = [
    500_000,
    4_000_000,
    16_000_000,
    2_000_000_000,
    -2_000_000_000,
    (1 << 31) + 4096,
    -(1 << 31) - 4096,
    99_900_000_000,
    -99_900_000_000,
];

/// `off` 处三秒内允许与原点相差的格数：越远，双精度每步舍入越大，按 180 步全朝一边算。
fn same(off: Coord) -> f64 {
    1e-4 + (off as f64).abs() * f64::EPSILON * 180.0
}

/// 以 `(off, off)` 为中心的一片水，池底在 y < 0。
fn lake(off: Coord) -> GridView {
    let mut g = GridView::flat();
    g.water_box(
        CellVec::new(off - 40, 0, off - 40),
        CellVec::new(off + 40, 0, off + 40),
    );
    g
}

fn sail(off: Coord) -> DVec3 {
    let (v, p) = (lake(off), BoatParams::default());
    let start = DVec3::new(off as f64 + 0.5, 0.75, off as f64 + 20.0);
    let drive = BoatDrive {
        throttle: 1.0,
        turn: 0.3,
    };
    let mut b = Boat::new(start, 0.0);
    for _ in 0..180 {
        b.step(&v, &p, drive, 1.0 / 60.0);
    }
    b.pos - start
}

fn ride(off: Coord) -> DVec3 {
    let (v, p) = (GridView::flat(), MountParams::default());
    let start = DVec3::new(off as f64 + 0.5, 0.0, off as f64 + 0.5);
    let drive = MountDrive {
        throttle: 1.0,
        turn: 0.3,
        jump: false,
    };
    let mut m = Mount::new(start, 0.0);
    for _ in 0..180 {
        m.step(&v, &p, drive, 1.0 / 60.0);
    }
    m.pos - start
}

#[test]
fn boats_and_mounts_move_as_at_the_origin() {
    let (boat, mount) = (sail(0), ride(0));
    assert!(boat.length() > 3.0 && mount.length() > 3.0);
    for off in FAR.into_iter().filter_map(from_i64) {
        let (b, m) = (sail(off), ride(off));
        assert!(b.distance(boat) < same(off), "船 {off}: {b:?} vs {boat:?}");
        assert!(
            m.distance(mount) < same(off),
            "坐骑 {off}: {m:?} vs {mount:?}"
        );
    }
}
