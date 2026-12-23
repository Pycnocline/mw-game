use glam::Vec3;
use mw_player::testing::GridView;
use mw_player::CellVec;
use mw_transport::{Boat, BoatDrive, BoatParams};

/// y = 0 一层水，池底在 y < 0。
fn lake() -> GridView {
    let mut g = GridView::flat();
    g.water_box(CellVec::new(-40, 0, -40), CellVec::new(40, 0, 40));
    g
}

const FORWARD: BoatDrive = BoatDrive {
    throttle: 1.0,
    turn: 0.0,
};

fn run(b: &mut Boat, v: &GridView, d: BoatDrive, secs: f32) {
    let p = BoatParams::default();
    for _ in 0..(secs * 60.0) as u32 {
        b.step(v, &p, d, 1.0 / 60.0);
    }
}

#[test]
fn settles_at_draft_from_above_and_below() {
    let v = lake();
    let want = 1.0 - BoatParams::default().draft;
    for start in [2.0, 0.3] {
        let mut b = Boat::new(Vec3::new(0.5, start, 0.5), 0.0);
        run(&mut b, &v, BoatDrive::default(), 3.0);
        assert!(
            (b.pos.y as f32 - want).abs() < 0.05,
            "{start} -> {}",
            b.pos.y
        );
    }
}

#[test]
fn accelerates_to_top_speed_heading_north_then_drifts_to_stop() {
    let v = lake();
    let mut b = Boat::new(Vec3::new(0.5, 0.75, 20.0), 0.0);
    run(&mut b, &v, FORWARD, 3.0);
    assert!((b.speed - BoatParams::default().water_speed).abs() < 0.01);
    assert!(b.pos.z < 10.0 && (b.pos.x - 0.5).abs() < 1e-3);
    run(&mut b, &v, BoatDrive::default(), 8.0);
    assert_eq!(b.speed, 0.0);
}

#[test]
fn wall_stops_the_hull_without_overlap() {
    let mut v = lake();
    for x in -3..=3 {
        v.block(x, 0, -5);
        v.block(x, 1, -5);
    }
    let mut b = Boat::new(Vec3::new(0.5, 0.75, 3.0), 0.0);
    run(&mut b, &v, FORWARD, 4.0);
    assert!(b.pos.z as f32 - BoatParams::default().half_width >= -4.0 - 1e-3);
    assert!(b.speed < 1.0);
}

#[test]
fn land_is_slow_and_result_does_not_depend_on_frame_split() {
    let v = GridView::flat();
    let mut b = Boat::new(Vec3::new(0.5, 0.0, 0.5), 0.0);
    run(&mut b, &v, FORWARD, 3.0);
    assert!((b.speed - BoatParams::default().land_speed).abs() < 0.01);

    let v = lake();
    let p = BoatParams::default();
    let mut a = Boat::new(Vec3::new(0.5, 0.75, 20.0), 0.0);
    let mut c = a;
    for _ in 0..40 {
        a.step(&v, &p, FORWARD, 1.0 / 20.0);
    }
    for _ in 0..120 {
        c.step(&v, &p, FORWARD, 1.0 / 60.0);
    }
    assert!(a.pos.distance(c.pos) < 0.05, "{:?} {:?}", a.pos, c.pos);
}
