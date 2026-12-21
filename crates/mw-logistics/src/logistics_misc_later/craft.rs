//! List cards, crafting from containers and manual disposal.

use crate::store::ItemStore;
use crate::{FluidId, ItemId, Stack};
use std::collections::VecDeque;

/// Items one wide filter card lists.
pub const WIDE_CARD_MAX: usize = 36;
/// Stacks the disposal bin can give back.
pub const BIN_RECOVER_MAX: usize = 10;
/// How long a disposed stack can be taken back, in milliseconds.
pub const BIN_RECOVER_MS: u64 = 60_000;

/// A filter card's item list with a size limit; the snapshot card and the
/// wide card differ only in the limit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListCard {
    cap: usize,
    items: Vec<ItemId>,
}

impl ListCard {
    /// An empty card listing up to `cap` items. The wide card uses [`WIDE_CARD_MAX`].
    pub fn new(cap: usize) -> Self {
        Self {
            cap,
            items: Vec::new(),
        }
    }

    /// The listed items.
    pub fn items(&self) -> &[ItemId] {
        &self.items
    }

    /// Whether `item` is listed.
    pub fn contains(&self, item: ItemId) -> bool {
        self.items.contains(&item)
    }

    /// Records the kinds found in a container. With `merge` the kinds are
    /// appended to the list, otherwise they replace it. Returns (added,
    /// dropped): kinds that did not fit are dropped.
    pub fn snapshot(&mut self, kinds: &[ItemId], merge: bool) -> (usize, usize) {
        if !merge {
            self.items.clear();
        }
        let (mut added, mut dropped) = (0, 0);
        for k in kinds {
            if self.items.contains(k) {
                continue;
            }
            if self.items.len() >= self.cap {
                dropped += 1;
            } else {
                self.items.push(*k);
                added += 1;
            }
        }
        (added, dropped)
    }
}

/// Crafts from containers: takes `inputs` from `sources` (in order), puts
/// `output` into `sources[out_to]`. All or nothing: when the inputs are not
/// all there, or the output does not fit, everything goes back and `false`
/// comes back. The cover bench passes one container, the linked bench up to
/// six. Crafting is manual only.
pub fn craft(
    sources: &mut [&mut dyn ItemStore],
    out_to: usize,
    inputs: &[Stack],
    output: Stack,
) -> bool {
    let mut taken: Vec<(usize, Stack)> = Vec::new();
    let mut ok = out_to < sources.len();
    for want in inputs {
        if !ok {
            break;
        }
        let mut left = want.count;
        for (i, s) in sources.iter_mut().enumerate() {
            if left == 0 {
                break;
            }
            while let Some(got) = s.take(left, &|x| x == want.item) {
                left -= got.count;
                taken.push((i, got));
                if left == 0 {
                    break;
                }
            }
        }
        ok = left == 0;
    }
    if ok {
        let put = sources[out_to].give(output);
        if put == output.count {
            return true;
        }
        if put > 0 {
            sources[out_to].take(put, &|x| x == output.item);
        }
    }
    for (i, s) in taken {
        sources[i].give(s);
    }
    false
}

/// Why the bin or sink refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotConfirmed;

/// Disposal bin: destroys what the player drops in, after a confirmation
/// each time. The last [`BIN_RECOVER_MAX`] stacks can be taken back for
/// [`BIN_RECOVER_MS`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DisposalBin {
    recent: VecDeque<(u64, Stack)>,
}

impl DisposalBin {
    /// Drops `stack` in at `now_ms`; `confirmed` is the player's answer.
    pub fn dispose(
        &mut self,
        now_ms: u64,
        stack: Stack,
        confirmed: bool,
    ) -> Result<(), NotConfirmed> {
        if !confirmed {
            return Err(NotConfirmed);
        }
        self.recent.push_back((now_ms, stack));
        while self.recent.len() > BIN_RECOVER_MAX {
            self.recent.pop_front();
        }
        Ok(())
    }

    /// Takes back every stack younger than [`BIN_RECOVER_MS`], newest
    /// first. Older ones are gone for good.
    pub fn recover(&mut self, now_ms: u64) -> Vec<Stack> {
        let fresh: Vec<Stack> = self
            .recent
            .iter()
            .rev()
            .filter(|(t, _)| now_ms.saturating_sub(*t) < BIN_RECOVER_MS)
            .map(|(_, s)| *s)
            .collect();
        self.recent.clear();
        fresh
    }
}

/// Disposal sink: destroys poured liquid after a confirmation and counts
/// the loss for the screen.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DisposalSink {
    lost: Vec<(FluidId, u64)>,
}

impl DisposalSink {
    /// Pours `ml` of `fluid` away.
    pub fn pour(&mut self, fluid: FluidId, ml: u32, confirmed: bool) -> Result<(), NotConfirmed> {
        if !confirmed {
            return Err(NotConfirmed);
        }
        match self.lost.iter_mut().find(|l| l.0 == fluid) {
            Some(l) => l.1 += u64::from(ml),
            None => self.lost.push((fluid, u64::from(ml))),
        }
        Ok(())
    }

    /// Total millilitres lost so far.
    pub fn lost_ml(&self) -> u64 {
        self.lost.iter().map(|l| l.1).sum()
    }

    /// Millilitres lost of one fluid.
    pub fn lost_of(&self, fluid: FluidId) -> u64 {
        self.lost.iter().find(|l| l.0 == fluid).map_or(0, |l| l.1)
    }
}
