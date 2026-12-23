//! 离原点很远时，船和坐骑开起来要和原点处一样（Issue #2472）。

use glam::{DVec3, IVec3};
use mw_player::testing::GridView;
use mw_transport::{Boat, BoatDrive, BoatParams, Mount, MountDrive, MountParams};

const SAME: f64 = 1e-4;
const FAR: [i32; 5] = [
    500_000,
    4_000_000,
    16_000_000,
    2_000_000_000,
    -2_000_000_000,
];

/// 以 `(off, off)` 为中心的一片水，池底在 y < 0。
fn lake(off: i32) -> GridView {
    let mut g = GridView::flat();
    g.water_box(
        IVec3::new(off - 40, 0, off - 40),
        IVec3::new(off + 40, 0, off + 40),
    );
    g
}

fn sail(off: i32) -> DVec3 {
    let (v, p) = (lake(off), BoatParams::default());
    let start = DVec3::new(f64::from(off) + 0.5, 0.75, f64::from(off) + 20.0);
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

fn ride(off: i32) -> DVec3 {
    let (v, p) = (GridView::flat(), MountParams::default());
    let start = DVec3::new(f64::from(off) + 0.5, 0.0, f64::from(off) + 0.5);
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
    for off in FAR {
        let (b, m) = (sail(off), ride(off));
        assert!(b.distance(boat) < SAME, "船 {off}: {b:?} vs {boat:?}");
        assert!(m.distance(mount) < SAME, "坐骑 {off}: {m:?} vs {mount:?}");
    }
}
