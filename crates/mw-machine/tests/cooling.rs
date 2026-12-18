//! Cooling: the rack takes 60 s a piece without power; the cooler takes 5 s a
//! piece and 30 ml of coolant, and returns 30 ml of warm fluid.
mod common;
use common::*;
use mw_logistics::client::Shared;
use mw_logistics::store::Tank;
use mw_machine::*;
use std::sync::{Arc, RwLock};

const COOLANT: u32 = 7;
const WARM: u32 = 8;

#[test]
fn the_rack_cools_each_piece_for_sixty_seconds() {
    let mut r = CoolingRack::new(2, 60_000);
    assert_eq!(r.put(0, 3), 2);
    assert_eq!(r.put(30_000, 1), 0);
    assert_eq!(r.take(59_999), 0);
    assert_eq!(r.take(60_000), 2);
    assert_eq!(r.put(60_000, 1), 1);
    assert_eq!(r.take(119_999), 0);
    assert_eq!(r.take(120_000), 1);
}

fn cooler(coolant: u32, out_cap: u32) -> (Cooler, Shared<Tank>, Shared<Tank>) {
    let inn = Arc::new(RwLock::new(Tank::new(10_000)));
    inn.write().unwrap().fill(COOLANT, coolant).unwrap();
    let out = Arc::new(RwLock::new(Tank::new(out_cap)));
    let spec = CoolerSpec {
        port: mw_power::Port {
            tier: 3,
            width: 1,
            ..port(0, 60)
        },
        slots: 2,
        cool_ms: 5000,
        power: 20,
        coolant: COOLANT,
        warm: WARM,
        ml_per_piece: 30,
    };
    (Cooler::new(spec, inn.clone(), out.clone()), inn, out)
}

struct Shared2(Arc<RwLock<Cooler>>);
impl mw_power::PowerClient for Shared2 {
    fn requests(&self, now: u64) -> Vec<mw_power::LoadReq> {
        self.0.read().unwrap().requests(now)
    }
    fn next_event_ms(&self, now: u64) -> Option<u64> {
        self.0.read().unwrap().next_event_ms(now)
    }
    fn step(&mut self, now: u64, g: &[u64]) {
        self.0.write().unwrap().step(now, g)
    }
}

fn run(avail: u64, slice: u64, end: u64) -> (u32, u32, u32) {
    let (mut c, inn, out) = cooler(1000, 1000);
    c.put(3);
    let c = Arc::new(RwLock::new(c));
    let mut p = plant(avail);
    p.add_client(Box::new(Shared2(c.clone())));
    let mut t = 0;
    while t < end {
        t += slice;
        p.advance_to(t).unwrap();
    }
    let done = c.write().unwrap().take();
    let cool = inn.read().unwrap().amount();
    let warm = out.read().unwrap().amount();
    (done, cool, warm)
}

#[test]
fn the_cooler_takes_coolant_and_returns_warm_fluid() {
    // Two slots: two pieces finish at 5 s, the third at 10 s.
    assert_eq!(run(1000, 1000, 5000), (2, 1000 - 90, 60));
    assert_eq!(run(1000, 1000, 10_000), (3, 1000 - 90, 90));
    assert_eq!(run(1000, 100, 10_000), run(1000, 10_000, 10_000));
}

#[test]
fn no_power_means_no_progress() {
    assert_eq!(run(0, 1000, 20_000).0, 0);
}

#[test]
fn a_full_warm_tank_holds_new_pieces_back() {
    let (mut c, _, _) = cooler(1000, 30);
    c.put(2);
    let c = Arc::new(RwLock::new(c));
    let mut p = plant(1000);
    p.add_client(Box::new(Shared2(c.clone())));
    p.advance_to(5000).unwrap();
    assert_eq!(c.write().unwrap().take(), 1);
    assert_eq!(c.read().unwrap().waiting(), 1);
}
