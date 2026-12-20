//! Item line: a chain of segments, each holding at most one packet.
//!
//! A packet needs a segment's full service time before moving on. In one
//! instant segments settle downstream first, so a freed segment can refill
//! but a packet never crosses two segments at the same time.

use crate::store::ItemStore;
use crate::{ItemId, Stack};

pub const PACKET: u32 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Segment {
    /// Service time for one packet, milliseconds. Must be positive.
    pub service_ms: u32,
    /// Largest packet this segment carries.
    pub packet: u32,
}

impl Segment {
    pub const NORMAL: Self = Self {
        service_ms: 1_000,
        packet: PACKET,
    };
    pub const FAST: Self = Self {
        service_ms: 500,
        packet: PACKET,
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Slot {
    stack: Stack,
    elapsed: u32,
}

/// Where a packet is, for drawing: segment index and progress in 1/1000.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PacketView {
    pub segment: usize,
    pub stack: Stack,
    pub permille: u32,
}

#[derive(Clone, Debug)]
pub struct Line {
    /// Items the entry may pull. Empty means anything.
    pub whitelist: Vec<ItemId>,
    segs: Vec<Segment>,
    slots: Vec<Option<Slot>>,
    now_ms: u64,
}

impl Line {
    pub fn new(segs: Vec<Segment>) -> Self {
        assert!(segs.iter().all(|s| s.service_ms > 0 && s.packet > 0));
        let slots = vec![None; segs.len()];
        Self {
            whitelist: Vec::new(),
            segs,
            slots,
            now_ms: 0,
        }
    }

    pub fn now_ms(&self) -> u64 {
        self.now_ms
    }

    /// True when a packet could enter right now.
    pub fn entry_free(&self) -> bool {
        self.slots[0].is_none()
    }

    /// Puts a packet into the entry segment. Gives it back when occupied.
    pub fn try_insert(&mut self, stack: Stack) -> Result<(), Stack> {
        if !self.entry_free() || stack.count > self.segs[0].packet {
            return Err(stack);
        }
        self.slots[0] = Some(Slot { stack, elapsed: 0 });
        Ok(())
    }

    /// Game time of the next change inside the line, or `None` when every
    /// packet is already waiting or the next event exceeds the game clock.
    pub fn next_event_ms(&self) -> Option<u64> {
        self.now_ms.checked_add(u64::from(self.next_service()?))
    }

    fn next_service(&self) -> Option<u32> {
        self.slots
            .iter()
            .zip(&self.segs)
            .filter_map(|(s, g)| {
                s.filter(|s| s.elapsed < g.service_ms)
                    .map(|s| g.service_ms - s.elapsed)
            })
            .min()
    }

    // 即使最后一段起初为空，也可能在本次起点进货。
    pub(crate) fn can_reach_exit(&self, dt: u64) -> bool {
        let last = self.slots.len() - 1;
        let elapsed = self.slots[last].map_or(0, |s| s.elapsed);
        dt >= u64::from(self.segs[last].service_ms.saturating_sub(elapsed))
    }

    /// Takes every packet out of the line, entry side first. Nothing is lost:
    /// the caller decides where the cargo goes.
    pub fn drain(&mut self) -> Vec<Stack> {
        self.slots
            .iter_mut()
            .filter_map(Option::take)
            .map(|s| s.stack)
            .collect()
    }

    pub fn in_transit(&self) -> u32 {
        self.slots.iter().flatten().map(|s| s.stack.count).sum()
    }

    pub fn packets(&self) -> impl Iterator<Item = PacketView> + '_ {
        self.slots.iter().enumerate().filter_map(|(i, s)| {
            s.map(|s| PacketView {
                segment: i,
                stack: s.stack,
                permille: (u64::from(s.elapsed) * 1_000 / u64::from(self.segs[i].service_ms))
                    as u32,
            })
        })
    }

    /// Advances game time by `dt` ms. `src` is offered the entry whenever it
    /// is free; `dst` receives from the last segment. Whatever `dst` refuses
    /// stays in the last segment.
    pub fn advance(&mut self, dt: u64, src: &mut dyn ItemStore, dst: &mut dyn ItemStore) {
        self.advance_with(dt, |line| line.pull(src), dst);
    }

    pub(crate) fn advance_with(
        &mut self,
        mut dt: u64,
        mut pull: impl FnMut(&mut Self),
        dst: &mut dyn ItemStore,
    ) {
        loop {
            self.settle(dst);
            if self.entry_free() {
                pull(self);
            }
            if dt == 0 {
                return;
            }
            let Some(next) = self.next_service() else {
                // 空线或所有包裹都在等出口，事件时钟仍须走完整个区间。
                self.now_ms += dt;
                return;
            };
            if dt < u64::from(next) {
                self.step(dt as u32);
                return;
            }
            self.step(next);
            dt -= u64::from(next);
        }
    }

    // Neither end is touched when the entry cannot pull and every packet
    // stays in transit. A packet already waiting must retry even for dt = 0.
    pub(crate) fn advance_in_flight(&mut self, dt: u64, pumped: bool) -> bool {
        if (!pumped && self.entry_free()) || dt > u64::from(u32::MAX) {
            return false;
        }
        let ms = dt as u32;
        if self
            .slots
            .iter()
            .zip(&self.segs)
            .any(|(slot, seg)| slot.is_some_and(|s| seg.service_ms.saturating_sub(s.elapsed) <= ms))
        {
            return false;
        }
        if ms > 0 {
            self.step(ms);
        }
        true
    }

    fn step(&mut self, ms: u32) {
        self.now_ms += u64::from(ms);
        for (s, g) in self.slots.iter_mut().zip(&self.segs) {
            if let Some(s) = s {
                s.elapsed = s.elapsed.saturating_add(ms).min(g.service_ms);
            }
        }
    }

    fn settle(&mut self, dst: &mut dyn ItemStore) {
        let n = self.slots.len();
        for i in (0..n).rev() {
            let Some(mut s) = self.slots[i] else { continue };
            if s.elapsed < self.segs[i].service_ms {
                continue;
            }
            if i + 1 == n {
                let took = dst.give(s.stack);
                s.stack.count -= took;
                self.slots[i] = (s.stack.count > 0).then_some(s);
            } else if self.slots[i + 1].is_none() {
                let cap = self.segs[i + 1].packet;
                let mv = s.stack.count.min(cap);
                self.slots[i + 1] = Some(Slot {
                    stack: Stack {
                        item: s.stack.item,
                        count: mv,
                    },
                    elapsed: 0,
                });
                s.stack.count -= mv;
                self.slots[i] = (s.stack.count > 0).then_some(s);
            }
        }
    }

    pub(crate) fn pull(&mut self, src: &mut dyn ItemStore) {
        let wl = &self.whitelist;
        let max = self.segs[0].packet;
        let packet = if wl.is_empty() {
            src.take_any(max)
        } else {
            src.take(max, &|i| wl.contains(&i))
        };
        if let Some(st) = packet {
            self.slots[0] = Some(Slot {
                stack: st,
                elapsed: 0,
            });
        }
    }

    /// Snapshot in-transit slots and clock without cloning fixed segment speeds.
    pub fn capture(&self) -> LineState {
        LineState {
            whitelist: self.whitelist.clone(),
            slots: self
                .slots
                .iter()
                .map(|o| {
                    o.map(|s| SlotState {
                        item: s.stack.item,
                        count: s.stack.count,
                        elapsed: s.elapsed,
                    })
                })
                .collect(),
            now_ms: self.now_ms,
        }
    }

    /// Restore in-transit slots and clock when segment lengths match.
    pub fn restore(&mut self, s: LineState) -> Result<(), &'static str> {
        if s.slots.len() != self.segs.len() {
            return Err("segment count mismatch");
        }
        self.whitelist = s.whitelist;
        self.slots = s
            .slots
            .into_iter()
            .map(|o| {
                o.map(|st| Slot {
                    stack: Stack {
                        item: st.item,
                        count: st.count,
                    },
                    elapsed: st.elapsed,
                })
            })
            .collect();
        self.now_ms = s.now_ms;
        Ok(())
    }
}

/// Captured state of one active slot inside a [`Line`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlotState {
    pub item: ItemId,
    pub count: u32,
    pub elapsed: u32,
}

/// Captured in-transit state and clock of a [`Line`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineState {
    pub whitelist: Vec<ItemId>,
    pub slots: Vec<Option<SlotState>>,
    pub now_ms: u64,
}
