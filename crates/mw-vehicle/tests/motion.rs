//! 开、停、浮、飞。
mod common;
use common::{at, boat, car, drive, fill, place, run, slab, speed, world, Land};
use mw_motion::Pose;
use mw_vehicle::{Cell, Controls, Grid, Part};

#[test]
fn car_drives_and_turns_right() {
    let (land, mut w) = (Land::flat(), world());
    let id = w.add(car(), &at(0.0, 1.0, 0.0)).unwrap();
    w.control(id, drive(1.0, 0.0));
    run(&mut w, &land, 240);
    let p = place(&w, id);
    assert!(p[2] < -20.0 && p[0].abs() < 1.0, "该往 -z 直走：{p:?}");
    w.control(id, drive(1.0, 1.0));
    run(&mut w, &land, 120);
    let q = place(&w, id);
    assert!(q[0] > p[0] + 3.0, "右转该往 +x：{q:?}");
    assert!(
        w.pose(id).unwrap().way_out([0.0, 1.0, 0.0])[1] > 0.9,
        "没翻"
    );
}

#[test]
fn parked_car_holds_on_slope_and_sleeps() {
    let (land, mut w) = (Land::new(|c| c[1] < c[2].div_euclid(4)), world());
    let id = w.add(car(), &at(0.0, 2.0, 0.0)).unwrap();
    run(&mut w, &land, 400);
    let p = place(&w, id);
    run(&mut w, &land, 1200);
    let q = place(&w, id);
    assert!((q[2] - p[2]).abs() < 0.05, "拉着手刹不该溜：{p:?} {q:?}");
    assert!(w.status(id).unwrap().asleep);
    let free = Controls {
        brake: false,
        manned: true,
        ..Controls::default()
    };
    w.control(id, free);
    run(&mut w, &land, 180);
    assert!(place(&w, id)[2] < q[2] - 2.0, "松开手刹该溜下去");
}

#[test]
fn half_weight_block_floats_half_under() {
    let (land, mut w) = (Land::sea(), world());
    let id = w
        .add(slab([5, 1, 5], Cell::block(0.5, 60.0)), &at(0.0, 0.0, 0.0))
        .unwrap();
    run(&mut w, &land, 900);
    let y = place(&w, id)[1];
    assert!((y + 0.5).abs() < 0.03, "一半重就该没一半：{y}");
}

#[test]
fn open_hull_floats_until_water_covers_the_rim() {
    let (land, mut w) = (Land::sea(), world());
    let dry = w.add(boat(), &at(0.0, -0.5, 0.0)).unwrap();
    let wet = w.add(boat(), &at(30.0, -4.0, 0.0)).unwrap();
    run(&mut w, &land, 60);
    assert_eq!(w.status(dry).unwrap().flood, 0.0);
    assert!(w.status(wet).unwrap().flood > 0.1, "边沿在水下就该进水");
}

#[test]
fn heated_envelope_lifts_and_holds_height() {
    let (land, mut w) = (Land::flat(), world());
    let mut g = Grid::new();
    fill(
        &mut g,
        [0, 0, 0],
        [8, 8, 8],
        Cell::part(0.04, 20.0, Part::Envelope),
    );
    fill(&mut g, [1, 1, 1], [7, 7, 7], Cell::block(0.0, 1.0));
    for x in 1..=7 {
        for y in 1..=7 {
            for z in 1..=7 {
                g.remove([x, y, z]);
            }
        }
    }
    g.set([4, -1, 4], Cell::part(2.0, 60.0, Part::Burner));
    let id = w.add(g, &at(0.0, 1.0, 0.0)).unwrap();
    assert!(w.status(id).unwrap().buoyant > 1.2);
    w.control(
        id,
        Controls {
            lift: 1.0,
            ..drive(0.0, 0.0)
        },
    );
    run(&mut w, &land, 300);
    let y = place(&w, id)[1];
    assert!(y > 8.0, "该升起来：{y}");
    w.control(id, drive(0.0, 0.0));
    run(&mut w, &land, 200);
    let y = place(&w, id)[1];
    run(&mut w, &land, 600);
    assert!((place(&w, id)[1] - y).abs() < 1.0, "松手该停在这个高度");
}

#[test]
fn no_engine_means_no_push() {
    let (land, mut w) = (Land::sea(), world());
    let mut g = boat();
    g.set([0, 0, 5], Cell::part(0.3, 60.0, Part::Propeller(5)));
    for z in 3..=4 {
        g.set([0, -1, z], Cell::part(0.1, 60.0, Part::Fin));
    }
    let id = w.add(g, &at(0.0, -0.8, 0.0)).unwrap();
    run(&mut w, &land, 300);
    let p = place(&w, id);
    w.control(id, drive(1.0, 1.0));
    run(&mut w, &land, 900);
    let q = place(&w, id);
    assert!((q[0] - p[0]).hypot(q[2] - p[2]) < 1.0, "没有发动机却动了");
}

#[test]
fn light_hull_with_many_fins_never_gains_speed() {
    let (land, mut w) = (Land::sea(), world());
    let mut g = slab([3, 1, 9], Cell::block(0.3, 60.0));
    for z in 4..9 {
        for y in -2..0 {
            g.set([1, y, z], Cell::part(0.07, 60.0, Part::Fin));
        }
    }
    let start = Pose {
        velocity: [5.0, 0.0, -20.0],
        ..at(0.0, -0.5, 0.0)
    };
    let id = w.add(g, &start).unwrap();
    for _ in 0..600 {
        w.step(&land);
        assert!(speed(&w, id) < 22.0, "没有动力却越来越快");
    }
}

#[test]
fn car_weighs_down_the_raft_it_stands_on() {
    let land = Land::sea();
    let depth = |loaded: bool| {
        let mut w = world();
        let raft = w
            .add(
                slab([11, 1, 13], Cell::block(0.4, 60.0)),
                &at(-5.0, -0.4, -6.0),
            )
            .unwrap();
        if loaded {
            w.add(car(), &at(0.0, 1.4, 0.0)).unwrap();
        }
        run(&mut w, &land, 600);
        place(&w, raft)[1]
    };
    let (empty, loaded) = (depth(false), depth(true));
    // 小车重约 20，筏面积 143。
    assert!(empty - loaded > 0.08, "车压上去筏该下沉：{empty} {loaded}");
}
