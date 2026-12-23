//! Coasting against the full round at every call.
use super::*;
use crate::client::Shared;
use crate::conduit::Family;
use crate::net_tree::{Segment as Seg, Start, Tree};
use crate::pump::{Drive, Pump};
use crate::store::{Chest, ItemStore};
use crate::Stack;
use mw_coord::coord;
use mw_power::PowerClient;
use mw_world::BlockPos;
use std::sync::{Arc, RwLock};

struct Dice(u64);

impl Dice {
    fn next(&mut self, n: u32) -> u32 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005);
        self.0 = self.0.wrapping_add(1);
        (self.0 >> 33) as u32 % n
    }
}

/// Root, a fork with a target and a second fork, and two or three targets there.
fn tree(d: &mut Dice) -> Tree {
    let [f, g] = [1, 2].map(|x| BlockPos::new(100 * x, 0, 0));
    let mut ends = vec![
        (Start::Root, End::Fork(f)),
        (Start::Fork(f), End::Target(BlockPos::new(1, 9, 0))),
        (Start::Fork(f), End::Fork(g)),
    ];
    for k in 0..2 + d.next(2) as i32 {
        ends.push((Start::Fork(g), End::Target(BlockPos::new(2, 9, coord(k)))));
    }
    let segments = ends.iter().map(|&(from, to)| {
        let long = 1 + d.next(3) as i32;
        Seg {
            from,
            to,
            cells: (0..long).map(|z| BlockPos::new(0, 5, coord(z))).collect(),
            tiers: (0..long).map(|_| d.next(8) as u8).collect(),
            wide: vec![d.next(3) == 0; long as usize],
        }
    });
    Tree {
        family: Family::ItemPipe,
        tag: 0,
        source: BlockPos::new(0, 9, 0),
        cells: Vec::new(),
        forks: vec![(f, 0, false), (g, 3, false)],
        segments: segments.collect(),
    }
}

struct Side {
    link: TreeLink,
    chests: Vec<Shared<Chest>>,
}

fn side(tree: &Tree, sizes: &[usize], in_full: bool) -> Side {
    let make = |&n: &usize| Arc::new(RwLock::new(Chest::new(n, 16)));
    let chests: Vec<Shared<Chest>> = sizes.iter().map(make).collect();
    let targets = chests[1..].iter().map(|c| c.clone() as _).collect();
    let mut link = TreeLink::new(tree, chests[0].clone(), targets).unwrap();
    link.in_full = in_full;
    Side { link, chests }
}

#[test]
fn coasting_matches_the_full_round_at_every_call() {
    let (mut coasted, mut moved) = (0, 0);
    for seed in 1..=300 {
        let mut d = Dice(seed);
        let tree = tree(&mut d);
        let count = tree.segments.len() - 1;
        let sizes: Vec<usize> = (0..count).map(|_| 1 + d.next(2) as usize).collect();
        let mut sides = [side(&tree, &sizes, false), side(&tree, &sizes, true)];
        let kind = d.next(3);
        let mut now = u64::from(d.next(2)) * 40_000;
        for step in 0..250 {
            let (op, at) = (d.next(20), d.next(count as u32) as usize);
            let (item, n) = (d.next(3), 1 + d.next(9));
            now += [0, 7, 50, 50, 50, 400, 3_000u64][d.next(7) as usize];
            let mut seen = Vec::new();
            for s in &mut sides {
                match op {
                    0..=2 => drop(s.chests[0].write().unwrap().give(Stack { item, count: n })),
                    3 | 4 => drop(s.chests[at].write().unwrap().take(n, &|_| true)),
                    5 => s.link.set_root_filter(vec![item; (n % 2) as usize]),
                    6 => drop(s.link.set_limit(at, (n > 3).then_some(n))),
                    7 if kind == 1 => s.link.set_pump(Some(Pump::started(Drive::Hand, now)), None),
                    8 | 9 if kind == 1 => drop(s.link.hand_pulse(now)),
                    7 if kind == 2 => {
                        let turns = n;
                        let pump = Pump::started(Drive::Clockwork { turns }, now);
                        s.link.set_pump(Some(pump), None);
                    }
                    10 => {
                        let mut state = s.link.capture();
                        // Now and then one line lags behind the others.
                        if n > 6 {
                            let line = &mut state.lines[at];
                            line.now_ms = line.now_ms.saturating_sub(u64::from(n) * 90);
                        }
                        s.link.restore(state).unwrap();
                    }
                    _ => {}
                }
                let next = s.link.next_event_ms(s.link.now_ms);
                s.link.step(now, &[]);
                let chests: Vec<_> = s.chests.iter().map(|c| c.read().unwrap().clone()).collect();
                seen.push((next, s.link.capture(), s.link.now_ms, chests));
            }
            assert_eq!(seen[0], seen[1], "seed {seed}, step {step}, op {op}");
            moved += usize::from(sides[0].link.in_transit() > 0);
            coasted += usize::from(sides[0].link.coast_to(now));
            sides[1].link.advance_to(now);
        }
    }
    assert!(moved > 10_000 && coasted > 10_000, "{moved} {coasted}");
}

#[test]
fn a_tree_without_a_root_line_stays_still() {
    let mut whole = tree(&mut Dice(1));
    whole.segments.remove(0);
    let sizes = vec![2; whole.segments.len()];
    let mut s = side(&whole, &sizes, false);
    let stack = Stack { item: 1, count: 9 };
    s.chests[0].write().unwrap().give(stack);
    s.link.deliver(5_000);
    assert_eq!(s.chests[0].read().unwrap().total(), 9);
    whole.segments.clear();
    TreeLink::new(&whole, s.chests[0].clone(), Vec::new())
        .unwrap()
        .deliver(5_000);
}
