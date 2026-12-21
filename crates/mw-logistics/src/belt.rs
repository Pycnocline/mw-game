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
    /// Service time of the segment it sits in, milliseconds.
    pub service_ms: u32,
}

#[derive(Clone, Debug)]
pub struct Line {
    /// Items the entry may pull. Empty means anything.
    pub whitelist: Vec<ItemId>,
    /// Most of one item kind the far end may hold, counting what is already
    /// in the line. `None` means no limit. A limiter pipe sets it.
    pub limit: Option<u32>,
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
            limit: None,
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
                service_ms: self.segs[i].service_ms,
            })
        })
    }

    /// Advances game time by `dt` ms. `src` is offered the entry whenever it
    /// is free; `dst` receives from the last segment. Whatever `dst` refuses
    /// stays in the last segment.
    pub fn advance(&mut self, dt: u64, src: &mut dyn ItemStore, dst: &mut dyn ItemStore) {
        self.advance_with(dt, |line, dst| line.pull(src, dst), dst);
    }

    pub(crate) fn advance_with(
        &mut self,
        mut dt: u64,
        mut pull: impl FnMut(&mut Self, &mut dyn ItemStore),
        dst: &mut dyn ItemStore,
    ) {
        loop {
            self.settle(dst);
            if self.entry_free() {
                pull(self, dst);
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

    // 限量管要看目标还有多少空位，所以取货时需要出口一端的库。
    pub(crate) fn pull(&mut self, src: &mut dyn ItemStore, dst: &dyn ItemStore) {
        let wl = &self.whitelist;
        let max = self.segs[0].packet;
        let packet = match self.limit {
            None if wl.is_empty() => src.take_any(max),
            None => src.take(max, &|i| wl.contains(&i)),
            Some(cap) => {
                // Only items the far end still has room for are pulled, so an item
                // that hit its cap never keeps the others from entering.
                let room = |i: ItemId| {
                    cap.saturating_sub(dst.held(i).unwrap_or(0).saturating_add(self.cargo_of(i)))
                };
                let got = src.take(max, &|i| (wl.is_empty() || wl.contains(&i)) && room(i) > 0);
                got.and_then(|st| {
                    let keep = st.count.min(room(st.item));
                    if keep < st.count {
                        src.give(Stack {
                            item: st.item,
                            count: st.count - keep,
                        });
                    }
                    (keep > 0).then_some(Stack { count: keep, ..st })
                })
            }
        };
        if let Some(st) = packet {
            self.slots[0] = Some(Slot {
                stack: st,
                elapsed: 0,
            });
        }
    }

    /// Cargo in the line, summed per item kind, in order of first appearance.
    pub fn cargo_by_item(&self) -> Vec<(ItemId, u32)> {
        let mut out: Vec<(ItemId, u32)> = Vec::new();
        for s in self.slots.iter().flatten() {
            match out.iter_mut().find(|(i, _)| *i == s.stack.item) {
                Some(e) => e.1 += s.stack.count,
                None => out.push((s.stack.item, s.stack.count)),
            }
        }
        out
    }

    /// Cargo of `item` anywhere in the line.
    pub fn cargo_of(&self, item: ItemId) -> u32 {
        self.slots
            .iter()
            .flatten()
            .filter(|s| s.stack.item == item)
            .map(|s| s.stack.count)
            .sum()
    }
}

mod state;
pub use state::{LineState, SlotState};
