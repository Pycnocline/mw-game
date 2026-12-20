//! Link tabs and the filter card.

use crate::store::{ItemStore, Tank};
use crate::{Blocked, ItemId, Stack};

/// Most tabs on one link cell.
pub const TABS_PER_CELL: usize = 6;
/// Time between two moves of a tab, in milliseconds.
pub const TAB_PERIOD_MS: u64 = 500;
/// Items one item tab moves per period.
pub const TAB_ITEMS: u32 = 4;
/// Millilitres one fluid tab moves per period.
pub const TAB_FLUID_ML: u32 = 500;
/// Entries a filter card lists.
pub const CARD_MAX: usize = 9;

/// How a filter card reads its list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardMode {
    /// Only listed items pass.
    Whitelist,
    /// Listed items are blocked.
    Blacklist,
}

/// The card already lists [`CARD_MAX`] items.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CardFull;

/// Filter card for tabs, covers and conduit faces.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilterCard {
    /// Whether the list allows or blocks.
    pub mode: CardMode,
    items: Vec<ItemId>,
}

impl FilterCard {
    /// An empty card. An empty whitelist passes nothing, an empty blacklist everything.
    pub fn new(mode: CardMode) -> Self {
        Self {
            mode,
            items: Vec::new(),
        }
    }

    /// Lists one more item; listing it twice changes nothing.
    pub fn add(&mut self, item: ItemId) -> Result<(), CardFull> {
        if self.items.contains(&item) {
            return Ok(());
        }
        if self.items.len() >= CARD_MAX {
            return Err(CardFull);
        }
        self.items.push(item);
        Ok(())
    }

    /// Whether `item` may pass.
    pub fn passes(&self, item: ItemId) -> bool {
        self.items.contains(&item) == (self.mode == CardMode::Whitelist)
    }
}

/// A link cell: up to six tabs sharing a face, each moving on its own period.
#[derive(Clone, Debug, Default)]
pub struct LinkCell {
    tabs: Vec<ItemTab>,
}

#[derive(Clone, Debug)]
struct ItemTab {
    next_ms: u64,
    card: Option<FilterCard>,
}

impl LinkCell {
    /// Adds an item tab at `now_ms`; its first move is one period later.
    /// The seventh tab is refused.
    pub fn add_tab(&mut self, now_ms: u64, card: Option<FilterCard>) -> bool {
        if self.tabs.len() >= TABS_PER_CELL {
            return false;
        }
        self.tabs.push(ItemTab {
            next_ms: now_ms + TAB_PERIOD_MS,
            card,
        });
        true
    }

    /// Number of tabs on the cell.
    pub fn tabs(&self) -> usize {
        self.tabs.len()
    }

    /// Runs every move due up to `now_ms`; returns the items moved. Tabs run
    /// in the order they were added.
    pub fn advance(
        &mut self,
        now_ms: u64,
        from: &mut dyn ItemStore,
        to: &mut dyn ItemStore,
    ) -> u32 {
        let mut moved = 0;
        for tab in &mut self.tabs {
            while tab.next_ms <= now_ms {
                tab.next_ms += TAB_PERIOD_MS;
                let card = tab.card.as_ref();
                let Some(s) = from.take(TAB_ITEMS, &|i| card.is_none_or(|c| c.passes(i))) else {
                    continue;
                };
                let n = to.give(s);
                if n < s.count {
                    from.give(Stack {
                        count: s.count - n,
                        ..s
                    });
                }
                moved += n;
            }
        }
        moved
    }
}

/// One fluid tab move: up to [`TAB_FLUID_ML`] from `from` into `to`.
/// A different fluid in `to` is refused and nothing moves.
pub fn fluid_tab_move(from: &mut Tank, to: &mut Tank) -> Result<u32, Blocked> {
    let Some((f, have)) = from.contents() else {
        return Err(Blocked::SourceEmpty);
    };
    if let Some((g, _)) = to.contents() {
        if g != f {
            return Err(Blocked::FluidMismatch);
        }
    }
    let n = have.min(TAB_FLUID_ML).min(to.space());
    if n == 0 {
        return Err(Blocked::ReceiverFull);
    }
    from.drain(n);
    to.fill(f, n)
}
