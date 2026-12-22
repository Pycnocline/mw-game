//! Running a branching run (design: networks-from-blocks, step 6.2).
//!
//! A [`TreeLink`] turns a scanned [`Tree`] into one grid client. Every segment is a [`Line`]. At
//! each fork a one-packet buffer sits between the upstream line and the exits; a [`Junction`]
//! (round robin plus optional per-exit whitelists) picks the exit. The whole run advances
//! event by event in a fixed segment order, so cutting time into different steps gives the same
//! result. Cargo is never destroyed: a refused packet stays where it is.
//!
//! The runtime knows nothing about chests or machines: the caller hands in one shared
//! [`ItemStore`] for the source and one per target, in the order of [`TreeLink::target_cells`].

mod fork;
mod idle;
mod pump;
mod settings;
mod state;
pub use state::{ForkState, TreeState};

use crate::belt::Line;
use crate::client::Shared;
use crate::grid::MotorPort;
use crate::junction::Junction;
use crate::net_tree::{End, Start, Tree};
use crate::pump::Pump;
use crate::store::{ItemStore, Nothing};
use crate::tier::{Class, Material, PipeRules, Size, TierRules};
use crate::{Blocked, ItemId, Stack};
use fork::{lock, Buf, ForkBuf, ForkIn, ForkOut, Ref};
use mw_power::{LoadReq, Power as Watts, PowerClient};
use mw_world::BlockPos;
use std::sync::{Arc, Mutex};

/// What a segment starts and ends at. Its cells stay with the scanned tree.
struct Joint {
    from: Start,
    to: End,
}

/// A running branching run.
pub struct TreeLink {
    segs: Vec<Joint>,
    lines: Vec<Line>,
    forks: Vec<(BlockPos, ForkBuf)>,
    source: Shared<dyn ItemStore>,
    targets: Vec<Shared<dyn ItemStore>>,
    now_ms: u64,
    /// Pump at the root line's entry (an extractor pipe). Without one the root line pulls itself.
    pump: Option<Pump>,
    /// Grid port of a motor pump.
    motor: Option<MotorPort>,
    /// Never coast: the reference for tests.
    #[cfg(test)]
    in_full: bool,
}

impl TreeLink {
    /// `targets[i]` receives from the i-th target segment, in [`Self::target_cells`] order.
    /// Fails if the number of targets does not match the tree.
    pub fn new(
        tree: &Tree,
        source: Shared<dyn ItemStore>,
        targets: Vec<Shared<dyn ItemStore>>,
    ) -> Result<Self, Blocked> {
        let want = tree
            .segments
            .iter()
            .filter(|s| matches!(s.to, End::Target(_)))
            .count();
        if targets.len() != want {
            return Err(Blocked::NoRoute);
        }
        let rule = |t: u8, wide: bool| {
            let m = Material {
                class: Class::Metal,
                tier: u32::from(t),
            };
            TierRules.item_segment(m, if wide { Size::Wide } else { Size::Standard })
        };
        let fork_meta = |f: BlockPos| {
            tree.forks
                .iter()
                .find(|x| x.0 == f)
                .map_or((0, false), |x| (x.1, x.2))
        };
        let lines = tree
            .segments
            .iter()
            .map(|s| {
                let mut segs: Vec<_> = s
                    .tiers
                    .iter()
                    .zip(&s.wide)
                    .map(|(&t, &w)| rule(t, w))
                    .collect();
                if segs.is_empty() {
                    // Two forks side by side: the hop takes the time of the downstream fork cell.
                    if let End::Fork(f) = s.to {
                        let (t, w) = fork_meta(f);
                        segs.push(rule(t, w));
                    }
                }
                Line::new(segs)
            })
            .collect();
        let forks = tree
            .forks
            .iter()
            .map(|&(f, _, _)| {
                let exits = tree
                    .segments
                    .iter()
                    .filter(|s| s.from == Start::Fork(f))
                    .count();
                let buf = Buf {
                    held: None,
                    choice: None,
                    junction: Junction::new(exits),
                    free: vec![false; exits],
                };
                (f, Arc::new(Mutex::new(buf)))
            })
            .collect();
        Ok(Self {
            segs: tree
                .segments
                .iter()
                .map(|s| Joint {
                    from: s.from,
                    to: s.to,
                })
                .collect(),
            lines,
            forks,
            source,
            targets,
            now_ms: 0,
            pump: None,
            motor: None,
            #[cfg(test)]
            in_full: false,
        })
    }

    /// The target endpoint blocks, in the order `targets` must be given.
    pub fn target_cells(tree: &Tree) -> Vec<BlockPos> {
        tree.segments
            .iter()
            .filter_map(|s| match s.to {
                End::Target(e) => Some(e),
                End::Fork(_) => None,
            })
            .collect()
    }

    /// Sets the whitelist of one exit of a fork (a sorter). `exit` counts the fork's exits in tree
    /// order. Returns false for an unknown fork or exit, or a list that is too long.
    pub fn set_list(&mut self, fork: BlockPos, exit: usize, list: Vec<ItemId>) -> bool {
        let Some((_, b)) = self.forks.iter().find(|f| f.0 == fork) else {
            return false;
        };
        let mut b = lock(b);
        exit < b.free.len() && b.junction.set_list(exit, list)
    }

    /// Items still travelling or waiting in forks.
    pub fn in_transit(&self) -> u32 {
        let lines: u32 = self.lines.iter().map(Line::in_transit).sum();
        lines
            + self
                .forks
                .iter()
                .map(|f| lock(&f.1).held.map_or(0, |s| s.count))
                .sum::<u32>()
    }

    /// Takes all cargo out, for a rebuild. Nothing is lost: the caller decides where it goes.
    pub fn drain(&mut self) -> Vec<Stack> {
        let mut out: Vec<Stack> = self.lines.iter_mut().flat_map(Line::drain).collect();
        for (_, b) in &self.forks {
            let mut b = lock(b);
            out.extend(b.held.take());
            b.choice = None;
        }
        out
    }

    fn fork_of(&self, f: BlockPos) -> &ForkBuf {
        &self
            .forks
            .iter()
            .find(|x| x.0 == f)
            .expect("segment ends at a known fork")
            .1
    }

    /// Which exit of its fork a segment is (0-based), for segments that start at a fork.
    fn exit_index(&self, i: usize) -> usize {
        let Start::Fork(f) = self.segs[i].from else {
            return 0;
        };
        self.segs[..i]
            .iter()
            .filter(|s| s.from == Start::Fork(f))
            .count()
    }

    /// Moves every line to `t` in segment order, then lets cargo settle across forks at `t`.
    fn step_to(&mut self, t: u64) {
        for _ in 0..=self.segs.len() {
            let before = self.in_transit_signature();
            // Downstream first: a line that has been idle must reach `t` before upstream cargo
            // arrives at `t`, or it would take that cargo as if it had been waiting since its old
            // clock and the trip would depend on how often the tree is stepped.
            for i in (0..self.segs.len()).rev() {
                self.refresh_free();
                let dt = t.saturating_sub(self.lines[i].now_ms());
                let mut src: Box<dyn ItemStore> = match self.segs[i].from {
                    Start::Root if self.pump.is_some() => Box::new(Nothing),
                    Start::Root => Box::new(Ref(self.source.clone())),
                    Start::Fork(f) => {
                        Box::new(ForkOut(self.fork_of(f).clone(), self.exit_index(i)))
                    }
                };
                let mut dst: Box<dyn ItemStore> = match self.segs[i].to {
                    End::Fork(f) => Box::new(ForkIn(self.fork_of(f).clone())),
                    End::Target(_) => {
                        let k = self.target_index(i).expect("target segment");
                        Box::new(Ref(self.targets[k].clone()))
                    }
                };
                self.lines[i].advance(dt, &mut *src, &mut *dst);
            }
            if self.in_transit_signature() == before {
                break;
            }
        }
        self.now_ms = t;
    }

    fn in_transit_signature(&self) -> (u32, Vec<Option<Stack>>) {
        (
            self.in_transit(),
            self.forks.iter().map(|f| lock(&f.1).held).collect(),
        )
    }

    fn advance_to(&mut self, now: u64) {
        if self.coast_to(now) {
            return;
        }
        // Settle first: cargo that became available since the last call starts moving now,
        // which creates the events the loop below walks through.
        self.step_to(self.now_ms);
        while let Some(t) = self.next_event().filter(|&t| t <= now) {
            self.step_to(t);
        }
        self.step_to(now.max(self.now_ms));
    }

    fn next_event(&self) -> Option<u64> {
        self.lines
            .iter()
            .filter_map(Line::next_event_ms)
            .filter(|&t| t > self.now_ms)
            .min()
    }
}

impl PowerClient for TreeLink {
    fn requests(&self, now_ms: u64) -> Vec<LoadReq> {
        self.pump_requests(now_ms)
    }

    fn next_event_ms(&self, now_ms: u64) -> Option<u64> {
        [self.next_event(), self.pump_due()]
            .into_iter()
            .flatten()
            .filter(|&t| t > now_ms)
            .min()
    }

    fn deliver(&mut self, now_ms: u64) {
        self.advance_to(now_ms);
    }

    fn step(&mut self, now_ms: u64, granted: &[Watts]) {
        self.advance_to(now_ms);
        self.pump_step(now_ms, granted);
    }
}
