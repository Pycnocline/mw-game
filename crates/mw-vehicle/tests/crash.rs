//! 撞击、断开、边界输入和可复现。
mod common;
use common::{at, boat, car, drive, place, run, slab, world, Land, DT};
use mw_motion::{Pose, Quat};
use mw_vehicle::{Cell, CraftId, Event, Grid, Part, Refuse, Tune, World};

fn momentum(w: &World) -> [f64; 3] {
    let mut sum = [0.0; 3];
    for id in w.ids() {
        let s = w.status(id).unwrap();
        let p = w.pose(id).unwrap();
        let v = p.surface_velocity(p.point_out(s.center.map(f64::from)));
        for i in 0..3 {
            sum[i] += f64::from(s.mass) * v[i];
        }
    }
    sum
}

#[test]
fn cutting_in_two_keeps_momentum() {
    let mut w = world();
    let start = Pose {
        velocity: [3.0, 0.0, -2.0],
        spin: [0.0, 2.0, 0.5],
        ..at(0.0, 50.0, 0.0)
    };
    let id = w
        .add(slab([9, 1, 1], Cell::block(1.0, 60.0)), &start)
        .unwrap();
    // 先拿掉中间一格的重量，免得把它带走的动量也算进来。
    w.edit(id, [4, 0, 0], Some(Cell::block(0.0, 60.0))).unwrap();
    let before = momentum(&w);
    let ev = w.edit(id, [4, 0, 0], None).unwrap();
    assert!(matches!(ev[..], [Event::Split { from, .. }] if from == id));
    let after = momentum(&w);
    for i in 0..3 {
        assert!((before[i] - after[i]).abs() < 1e-2, "{before:?} {after:?}");
    }
}

#[test]
fn fast_body_stops_at_wall() {
    for phase in 0..4 {
        let land = Land::new(|c| c[2] == -60);
        let mut w = World::new(
            DT,
            Tune {
                gravity: 0.0,
                break_craft: false,
                ..Tune::default()
            },
        );
        let start = Pose {
            velocity: [0.0, 0.0, -400.0],
            ..at(0.0, 0.0, f64::from(phase) * 0.4)
        };
        let id = w
            .add(slab([8, 8, 8], Cell::block(1.0, 60.0)), &start)
            .unwrap();
        run(&mut w, &land, 180);
        assert!(place(&w, id)[2] > -60.0, "穿墙了");
    }
}

#[test]
fn weaker_side_breaks() {
    let hit = |wall: f32| {
        let land = Land {
            toughness: wall,
            ..Land::new(|c| c[2] < -20)
        };
        let mut w = World::new(
            DT,
            Tune {
                gravity: 0.0,
                break_ground: true,
                ..Tune::default()
            },
        );
        let start = Pose {
            velocity: [0.0, 0.0, -30.0],
            ..at(0.0, 0.0, 0.0)
        };
        w.add(slab([3, 3, 3], Cell::block(2.0, 50.0)), &start)
            .unwrap();
        let (mut own, mut ground) = (0, 0);
        for _ in 0..80 {
            for e in w.step(&land) {
                own += usize::from(matches!(e, Event::CellBroken { .. }));
                ground += usize::from(matches!(e, Event::GroundBroken(_)));
            }
        }
        (own, ground)
    };
    let (own, ground) = hit(5.0);
    assert!(own == 0 && ground > 0, "软墙该碎：{own} {ground}");
    let (own, ground) = hit(5000.0);
    assert!(own > 0 && ground == 0, "硬墙该把车撞碎：{own} {ground}");
}

#[test]
fn loose_wheel_drops_instead_of_falling_forever() {
    let mut w = world();
    let id = w.add(car(), &at(0.0, 5.0, 0.0)).unwrap();
    let ev = w.edit(id, [2, 1, 3], None).unwrap();
    assert!(
        matches!(ev[..], [Event::CellBroken { cell: [2, 0, 3], was, .. }] if was.part == Part::Wheel)
    );
    assert_eq!(w.ids().count(), 1);
}

#[test]
fn diagonal_envelope_stays_together() {
    let cloth = Cell::part(0.04, 20.0, Part::Envelope);
    let mut g = Grid::new();
    g.set([0, 0, 0], cloth);
    g.set([1, 1, 0], cloth);
    assert_eq!(g.split().len(), 1);
    g.set([2, 2, 0], Cell::block(0.5, 10.0));
    assert_eq!(g.split().len(), 2);
}

#[test]
fn far_traffic_does_not_wake_the_sleeping() {
    let (land, mut w) = (Land::flat(), world());
    let b = w
        .add(slab([3, 3, 3], Cell::block(0.5, 60.0)), &at(0.0, 0.0, 0.0))
        .unwrap();
    let c = w.add(car(), &at(200.0, 1.0, 0.0)).unwrap();
    run(&mut w, &land, 200);
    assert!(w.status(b).unwrap().asleep);
    w.control(c, drive(1.0, 0.0));
    for _ in 0..900 {
        w.step(&land);
        assert!(w.status(b).unwrap().asleep);
    }
    assert!(w.terrain_chunks() < 120, "走远的地形该卸掉");
}

#[test]
fn digging_under_a_sleeper_wakes_it() {
    let mut w = world();
    let id = w
        .add(slab([2, 2, 2], Cell::block(0.5, 60.0)), &at(0.0, 0.0, 0.0))
        .unwrap();
    run(&mut w, &Land::flat(), 200);
    assert!(w.status(id).unwrap().asleep);
    let pit = Land::new(|c| c[1] < 0 && !((-1..4).contains(&c[0]) && (-1..4).contains(&c[2])));
    for x in -1..4 {
        for z in -1..4 {
            for y in -16..0 {
                w.ground_changed([x, y, z]);
            }
        }
    }
    run(&mut w, &pit, 60);
    assert!(place(&w, id)[1] < -2.0);
}

#[test]
fn bad_input_is_refused() {
    let mut w = world();
    let nan = f64::NAN;
    let good = at(0.0, 5.0, 0.0);
    let wheel = slab([1, 1, 1], Cell::part(1.0, 1.0, Part::Wheel));
    assert_eq!(w.add(Grid::new(), &good), Err(Refuse::Empty));
    assert_eq!(w.add(wheel, &good), Err(Refuse::Empty));
    let bad = slab([1, 1, 1], Cell::block(f32::NAN, 1.0));
    assert_eq!(w.add(bad, &good), Err(Refuse::BadCell));
    let long = slab([300, 1, 1], Cell::block(1.0, 1.0));
    assert_eq!(w.add(long, &good), Err(Refuse::TooBig));
    let mut two = car();
    two.set([0, 9, 0], Cell::block(1.0, 1.0));
    assert_eq!(w.add(two, &good), Err(Refuse::Apart));
    assert_eq!(w.add(car(), &at(nan, 0.0, 0.0)), Err(Refuse::BadPose));
    let id = w.add(car(), &good).unwrap();
    let zero = Pose {
        turn: Quat([0.0; 4]),
        ..good
    };
    assert_eq!(w.set_pose(id, &zero), Err(Refuse::BadPose));
    let far = w.edit(id, [250, 1, 0], Some(Cell::block(1.0, 1.0)));
    assert_eq!(far, Err(Refuse::TooBig));
    assert_eq!(w.grid(id), Some(&car()), "拒绝后格子不该变");
    assert_eq!(w.edit(CraftId(99), [0; 3], None), Err(Refuse::Missing));
}

#[test]
fn removing_every_cell_removes_the_craft() {
    let mut w = world();
    let id = w
        .add(slab([2, 1, 1], Cell::block(1.0, 1.0)), &at(0.0, 5.0, 0.0))
        .unwrap();
    let ev = w
        .edit_many(id, &[([0, 0, 0], None), ([1, 0, 0], None)])
        .unwrap();
    assert_eq!(ev, vec![Event::Gone(id)]);
    assert_eq!(w.ids().count(), 0);
}

#[test]
fn flood_survives_save_and_load() {
    let (land, mut w) = (Land::sea(), world());
    let id = w.add(boat(), &at(0.0, -4.0, 0.0)).unwrap();
    run(&mut w, &land, 60);
    let (pose, memory) = (w.pose(id).unwrap(), w.memory(id).unwrap());
    let grid = w.grid(id).unwrap().clone();
    let mut again = world();
    let copy = again.add(grid, &pose).unwrap();
    again.recall(copy, &memory);
    assert_eq!(
        again.status(copy).unwrap().flood,
        w.status(id).unwrap().flood
    );
    assert_eq!(again.memory(copy).unwrap(), memory);
}

#[test]
fn same_inputs_give_same_bits() {
    let once = || {
        let land = Land {
            toughness: 40.0,
            ..Land::new(|c| c[1] < (c[0].div_euclid(7) + c[2].div_euclid(5)).rem_euclid(3))
        };
        let mut w = World::new(
            DT,
            Tune {
                break_ground: true,
                ..Tune::default()
            },
        );
        for i in 0..6 {
            let start = Pose {
                velocity: [f64::from(i) * 4.0 - 10.0, -8.0, -15.0],
                ..at(f64::from(i % 3) * 6.0, 6.0 + f64::from(i / 3) * 5.0, 0.0)
            };
            let id = w.add(car(), &start).unwrap();
            w.control(id, drive(1.0, 0.3));
        }
        let mut events = Vec::new();
        for _ in 0..400 {
            events.extend(w.step(&land));
        }
        let poses: Vec<_> = w.ids().map(|id| w.pose(id).unwrap()).collect();
        (poses, events)
    };
    let (a, b) = (once(), once());
    assert!(!a.1.is_empty(), "该撞碎些东西");
    assert!(a == b);
}
