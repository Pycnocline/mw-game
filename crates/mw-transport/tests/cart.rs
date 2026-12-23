//! 矿车沿轨道走：直线、弯道、上坡、尽头、加速与岔路。期望位置按轨道摆法手推。

use glam::Vec3;
use mw_coord::{coord3, Coord};
use mw_player::CellVec;
use mw_transport::{Cart, CartDrive, CartParams, Heading, Rail, RailView};
use std::collections::BTreeMap;

struct Track(BTreeMap<[Coord; 3], Rail>);

impl RailView for Track {
    fn rail(&self, c: CellVec) -> Option<Rail> {
        self.0.get(&c.to_array()).copied()
    }
}

fn track(cells: &[[i32; 3]]) -> Track {
    Track(cells.iter().map(|&c| (coord3(c), Rail::Plain)).collect())
}

const PUSH: CartDrive = CartDrive {
    throttle: 1.0,
    turn: 0.0,
    flip: false,
};

fn run(cart: &mut Cart, rails: &Track, drive: CartDrive, secs: f32) {
    for _ in 0..(secs * 20.0) as u32 {
        cart.step(rails, &CartParams::default(), drive, 0.05);
    }
}

#[test]
fn follows_a_corner_and_stops_at_the_end() {
    // 向东两格后拐向南两格。
    let rails = track(&[[0, 0, 0], [1, 0, 0], [2, 0, 0], [2, 0, 1], [2, 0, 2]]);
    let mut cart = Cart::new(&rails, CellVec::ZERO, Heading::East).unwrap();
    run(&mut cart, &rails, PUSH, 10.0);
    assert_eq!(cart.cell, CellVec::new(2, 0, 2));
    assert_eq!(cart.pos(), Vec3::new(2.5, 0.125, 3.0));
    assert_eq!(cart.speed, 0.0);
}

#[test]
fn climbs_one_block_steps() {
    let rails = track(&[[0, 0, 0], [1, 0, 0], [2, 1, 0], [3, 1, 0]]);
    let mut cart = Cart::new(&rails, CellVec::ZERO, Heading::East).unwrap();
    run(&mut cart, &rails, PUSH, 10.0);
    assert_eq!(cart.cell, CellVec::new(3, 1, 0));
}

#[test]
fn booster_launches_and_coasting_stays_under_the_cap() {
    let mut cells = track(&(0..40).map(|x| [x, 0, 0]).collect::<Vec<_>>());
    for x in 0..6 {
        cells.0.insert([x, 0, 0], Rail::Booster);
    }
    let mut cart = Cart::new(&cells, CellVec::ZERO, Heading::East).unwrap();
    run(&mut cart, &cells, CartDrive::default(), 1.0);
    assert!(cart.speed > 8.0 && cart.speed <= 12.0, "{cart:?}");
}

#[test]
fn junction_takes_the_side_the_driver_asks_for() {
    let rails = track(&[[0, 0, 0], [1, 0, 0], [2, 0, 0], [1, 0, -1], [1, 0, 1]]);
    for (turn, end) in [(1.0, [1, 0, 1]), (-1.0, [1, 0, -1]), (0.0, [2, 0, 0])] {
        let mut cart = Cart::new(&rails, CellVec::ZERO, Heading::East).unwrap();
        run(&mut cart, &rails, CartDrive { turn, ..PUSH }, 5.0);
        assert_eq!(cart.cell.to_array(), end);
    }
}

#[test]
fn braking_stops_then_reverses() {
    let rails = track(&(0..20).map(|x| [x, 0, 0]).collect::<Vec<_>>());
    let mut cart = Cart::new(&rails, CellVec::new(10, 0, 0), Heading::East).unwrap();
    run(&mut cart, &rails, PUSH, 1.0);
    let brake = CartDrive {
        throttle: -1.0,
        ..Default::default()
    };
    run(&mut cart, &rails, brake, 2.0);
    let stopped = cart.pos().x;
    assert_eq!(cart.speed, 0.0);
    let flip = CartDrive {
        flip: true,
        ..Default::default()
    };
    cart.step(&rails, &CartParams::default(), flip, 0.05);
    run(&mut cart, &rails, PUSH, 2.0);
    assert!(cart.pos().x < stopped - 1.0, "{cart:?}");
}
