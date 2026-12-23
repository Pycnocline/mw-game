//! Long-haul links and the press conduit.

use crate::fluid::FluidSegment;
use crate::store::{ItemStore, Tank};
use crate::tier::Heat;
use crate::{FluidId, Stack};
use mw_coord::{delta, Coord};
use std::collections::VecDeque;

/// Longest long-haul run, in cells.
pub const LONGHAUL_MAX_CELLS: u32 = 1_024;
/// Milliseconds between two packets.
pub const LONGHAUL_INTERVAL_MS: u64 = 1_000;
/// Items per packet.
pub const LONGHAUL_ITEMS: u32 = 16;
/// Millilitres per packet.
pub const LONGHAUL_ML: u32 = 16_000;
/// Delay per cell of distance, in milliseconds.
pub const LONGHAUL_MS_PER_CELL: u64 = 10;
/// Millilitres per press conduit segment.
pub const PRESS_SEGMENT_ML: u32 = 4_000;
/// Hottest fluid the press conduit takes.
pub const PRESS_RATING: Heat = Heat::Hot;
/// Milliseconds between two draws of the press conduit's extraction face.
pub const PRESS_FACE_INTERVAL_MS: u64 = 500;
/// Most millilitres one face draw takes.
pub const PRESS_FACE_ML: u32 = 2_000;

/// Distance between two ports on one straight line, 1 to
/// [`LONGHAUL_MAX_CELLS`]; `None` when they do not share a line or are too
/// far apart.
pub fn straight_distance(a: [Coord; 3], b: [Coord; 3]) -> Option<u32> {
    let diff: Vec<u32> = (0..3).map(|i| delta(a[i], b[i]).unsigned_abs()).collect();
    let moving = diff.iter().filter(|d| **d > 0).count();
    let d = diff.iter().fold(0u32, |sum, d| sum.saturating_add(*d));
    (moving == 1 && d <= LONGHAUL_MAX_CELLS).then_some(d)
}

/// A pair of ports with a straight run between them. Packets leave once a
/// second and arrive `distance * 10` ms later; a packet the far side cannot
/// take waits and retries every second, and nothing new is sent meanwhile.
#[derive(Clone, Debug)]
struct Haul<T> {
    delay_ms: u64,
    next_send: u64,
    flying: VecDeque<(u64, T)>,
    blocked: bool,
}

impl<T: Copy> Haul<T> {
    fn new(distance: u32, now_ms: u64) -> Self {
        Self {
            delay_ms: u64::from(distance) * LONGHAUL_MS_PER_CELL,
            next_send: now_ms + LONGHAUL_INTERVAL_MS,
            flying: VecDeque::new(),
            blocked: false,
        }
    }

    fn run(
        &mut self,
        until_ms: u64,
        mut take: impl FnMut() -> Option<T>,
        mut deliver: impl FnMut(T) -> Option<T>,
    ) {
        loop {
            let arrive = self.flying.front().map(|f| f.0).filter(|t| *t <= until_ms);
            let send = (self.next_send <= until_ms).then_some(self.next_send);
            match (arrive, send) {
                (Some(a), s) if s.is_none_or(|s| a <= s) => {
                    let (_, cargo) = self.flying.pop_front().unwrap_or_else(|| unreachable!());
                    match deliver(cargo) {
                        None => self.blocked = false,
                        Some(rest) => {
                            self.blocked = true;
                            self.flying.push_front((a + LONGHAUL_INTERVAL_MS, rest));
                        }
                    }
                }
                (_, Some(s)) => {
                    self.next_send += LONGHAUL_INTERVAL_MS;
                    if !self.blocked {
                        if let Some(c) = take() {
                            self.flying.push_back((s + self.delay_ms, c));
                        }
                    }
                }
                _ => break,
            }
        }
    }
}

/// An item long-haul link.
#[derive(Clone, Debug)]
pub struct ItemHaul(Haul<Stack>);

impl ItemHaul {
    /// A link over `distance` cells created at `now_ms`; `None` when the
    /// distance is 0 or above [`LONGHAUL_MAX_CELLS`].
    pub fn new(distance: u32, now_ms: u64) -> Option<Self> {
        (1..=LONGHAUL_MAX_CELLS)
            .contains(&distance)
            .then(|| Self(Haul::new(distance, now_ms)))
    }

    /// Travel time of a packet, in milliseconds.
    pub fn delay_ms(&self) -> u64 {
        self.0.delay_ms
    }

    /// Items on their way.
    pub fn in_flight(&self) -> u32 {
        self.0.flying.iter().map(|f| f.1.count).sum()
    }

    /// Runs the link up to `until_ms` from `src` into `dst`.
    pub fn run(&mut self, until_ms: u64, src: &mut dyn ItemStore, dst: &mut dyn ItemStore) {
        let src = std::cell::RefCell::new(src);
        self.0.run(
            until_ms,
            || src.borrow_mut().take(LONGHAUL_ITEMS, &|_| true),
            |s| {
                let put = dst.give(s);
                (put < s.count).then_some(Stack {
                    count: s.count - put,
                    ..s
                })
            },
        );
    }
}

/// A fluid long-haul link.
#[derive(Clone, Debug)]
pub struct FluidHaul(Haul<(FluidId, u32)>);

impl FluidHaul {
    /// A link over `distance` cells created at `now_ms`.
    pub fn new(distance: u32, now_ms: u64) -> Option<Self> {
        (1..=LONGHAUL_MAX_CELLS)
            .contains(&distance)
            .then(|| Self(Haul::new(distance, now_ms)))
    }

    /// Travel time of a packet, in milliseconds.
    pub fn delay_ms(&self) -> u64 {
        self.0.delay_ms
    }

    /// Millilitres on their way.
    pub fn in_flight(&self) -> u32 {
        self.0.flying.iter().map(|f| (f.1).1).sum()
    }

    /// Runs the link up to `until_ms` from `src` into `dst`.
    pub fn run(&mut self, until_ms: u64, src: &mut Tank, dst: &mut Tank) {
        let src = std::cell::RefCell::new(src);
        self.0.run(
            until_ms,
            || src.borrow_mut().drain(LONGHAUL_ML),
            |(f, ml)| {
                let put = dst.fill(f, ml).unwrap_or(0);
                (put < ml).then_some((f, ml - put))
            },
        );
    }
}

/// A press conduit segment: 4,000 ml, same rate rule as other fluid conduits.
pub fn press_segment() -> FluidSegment {
    FluidSegment {
        capacity_ml: PRESS_SEGMENT_ML,
        rate_ml_per_s: PRESS_SEGMENT_ML,
    }
}

/// The press conduit's extraction face: up to [`PRESS_FACE_ML`] every
/// [`PRESS_FACE_INTERVAL_MS`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PressFace {
    next_ms: u64,
}

impl PressFace {
    /// A face created at `now_ms`.
    pub fn new(now_ms: u64) -> Self {
        Self {
            next_ms: now_ms + PRESS_FACE_INTERVAL_MS,
        }
    }

    /// Runs every draw due up to `until_ms` from `src` into `dst`. Returns ml moved.
    pub fn run(&mut self, until_ms: u64, src: &mut Tank, dst: &mut Tank) -> u32 {
        let mut moved = 0;
        while self.next_ms <= until_ms {
            self.next_ms += PRESS_FACE_INTERVAL_MS;
            let Some((fluid, have)) = src.contents() else {
                continue;
            };
            if dst.contents().is_some_and(|(f, _)| f != fluid) {
                continue;
            }
            let n = PRESS_FACE_ML.min(have).min(dst.space());
            if let Some((f, ml)) = src.drain(n) {
                moved += dst.fill(f, ml).unwrap_or(0);
            }
        }
        moved
    }
}
