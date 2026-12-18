//! The furnace acceptance cases of the structures design: preheat, overtemperature,
//! power loss and bricks. One power unit is 1000 energy.
mod common;
use common::*;
use mw_machine::*;
use std::sync::{Arc, RwLock};

fn rig(target: u32, batches: u64, bricks: u32, avail: u64) -> (Plant, Arc<RwLock<Furnace>>) {
    let spec = FurnaceSpec {
        port: mw_power::Port {
            tier: 3,
            width: 1,
            ..port(0, 50)
        },
        heat_power: 40,
        stations: 1,
        brick_every: 20,
    };
    let recipe = FurnaceRecipe {
        temp_deg: 1500,
        duration_ms: 10_000,
        power: 20,
    };
    let mut f = Furnace::new(spec, recipe);
    f.order(batches, target).unwrap();
    f.add_bricks(bricks);
    let f = Arc::new(RwLock::new(f));
    let mut p = plant(avail);
    p.add_client(Box::new(FurnaceHandle(f.clone())));
    (p, f)
}

/// Seconds at which each delivery happened, stepping `slice` ms at a time.
fn deliveries(target: u32, n: u64, slice: u64) -> Vec<u64> {
    let (mut p, f) = rig(target, n, 99, 1000);
    let mut out = Vec::new();
    let mut t = 0;
    while out.len() < n as usize && t < 400_000 {
        t += slice;
        p.advance_to(t).unwrap();
        while f.read().unwrap().delivered() > out.len() as u64 {
            out.push(t);
        }
    }
    out
}

#[test]
fn preheat_and_overtemperature_table() {
    for slice in [1000, 100] {
        let a = deliveries(1500, 10, slice);
        assert_eq!((a[0], a[1], a[4], a[9]), (25_000, 35_000, 65_000, 115_000));
        let b = deliveries(2000, 10, slice);
        assert_eq!((b[0], b[1], b[4], b[9]), (29_000, 38_000, 65_000, 110_000));
    }
}

#[test]
fn energy_matches_the_worked_numbers() {
    let (mut p, f) = rig(1500, 5, 99, 1000);
    p.advance_to(65_000).unwrap();
    assert_eq!(f.read().unwrap().delivered(), 5);
    // 15 s heating at 40, then 5 batches of 10 s at hold 10 plus process 20.
    assert_eq!(f.read().unwrap().energy_used(), (600 + 5 * 300) * UNIT);
    let (mut p, f) = rig(2000, 5, 99, 1000);
    p.advance_to(65_000).unwrap();
    assert_eq!(f.read().unwrap().energy_used(), (800 + 5 * 270) * UNIT);
}

#[test]
fn losing_power_cools_the_furnace_and_pauses_the_batch() {
    // 2000 degrees, batch locked at 9 s from 20 s. Power off at 24 s, back at 28 s.
    let (mut p, f) = rig(2000, 2, 99, 1000);
    p.advance_to(24_000).unwrap();
    assert_eq!(f.read().unwrap().progress_ms(), vec![4000]);
    let (mut p, f) = rig_with_cut(2000, 24_000, 28_000);
    p.advance_to(28_000).unwrap();
    assert_eq!(f.read().unwrap().temp_deg(), 1800);
    p.advance_to(33_000).unwrap();
    assert_eq!(f.read().unwrap().delivered(), 1);
    assert_eq!(f.read().unwrap().running(), 1); // the second batch started at once
}

#[test]
fn a_cooler_furnace_waits_for_the_recipe_temperature() {
    // Power back at 36 s: 1400 degrees, one second of heating, delivery at 42 s.
    let (mut p, f) = rig_with_cut(2000, 24_000, 36_000);
    p.advance_to(36_000).unwrap();
    assert_eq!(f.read().unwrap().temp_deg(), 1400);
    p.advance_to(42_000).unwrap();
    assert_eq!(f.read().unwrap().delivered(), 1);
}

#[test]
fn cut_slicing_gives_the_same_state() {
    let run = |slice: u64| {
        let (mut p, f) = rig_with_cut(2000, 24_000, 28_000);
        let mut t = 0;
        while t < 60_000 {
            t += slice;
            p.advance_to(t).unwrap();
        }
        let f = f.read().unwrap();
        (f.delivered(), f.temp_deg(), f.energy_used())
    };
    assert_eq!(run(1000), run(60_000));
    assert_eq!(run(100), run(7500));
}

#[test]
fn a_brick_is_taken_for_the_first_and_twenty_first_batch() {
    let (mut p, f) = rig(1500, 30, 1, 1000);
    p.advance_to(15_000 + 20 * 10_000 + 5_000).unwrap();
    assert_eq!(f.read().unwrap().delivered(), 20);
    assert_eq!(f.read().unwrap().bricks(), 0);
    assert_eq!(
        f.read().unwrap().blocked(),
        Some(FurnaceBlock::MissingBricks)
    );
    f.write().unwrap().add_bricks(1);
    p.advance_to(15_000 + 20 * 10_000 + 6_000).unwrap();
    assert_eq!(f.read().unwrap().running(), 1);
    assert_eq!(f.read().unwrap().bricks(), 0);
}

/// Gives the furnace no power from `off` to `on` ms, and reports both instants.
struct Cutter {
    inner: FurnaceHandle,
    off: u64,
    on: u64,
}

impl mw_power::PowerClient for Cutter {
    fn requests(&self, now: u64) -> Vec<mw_power::LoadReq> {
        self.inner.requests(now)
    }
    fn next_event_ms(&self, now: u64) -> Option<u64> {
        let own = [self.off, self.on].into_iter().find(|&t| t > now);
        [self.inner.next_event_ms(now), own]
            .into_iter()
            .flatten()
            .min()
    }
    fn step(&mut self, now: u64, granted: &[u64]) {
        let cut = now >= self.off && now < self.on;
        let none = vec![0; granted.len()];
        self.inner.step(now, if cut { &none } else { granted });
    }
}

fn rig_with_cut(target: u32, off: u64, on: u64) -> (Plant, Arc<RwLock<Furnace>>) {
    let (_, f) = rig(target, 2, 99, 1000);
    let mut p = plant(1000);
    let inner = FurnaceHandle(f.clone());
    p.add_client(Box::new(Cutter { inner, off, on }));
    (p, f)
}
