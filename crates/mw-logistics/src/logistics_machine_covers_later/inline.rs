//! Inline devices that sit directly between two containers: filter,
//! regulator, splitter and recipe filter.

use super::cards::{TagCard, WearCard};
use crate::store::ItemStore;
use crate::{ItemId, Stack};
use std::collections::{BTreeMap, BTreeSet};

/// Items the inline filter whitelist holds.
pub const INLINE_WHITELIST_MAX: usize = 9;
/// Fewest and most items one splitter share takes.
pub const SHARE_RANGE: (u8, u8) = (1, 16);

/// Facts about an item the cards read; the caller looks them up.
#[derive(Clone, Copy, Debug, Default)]
pub struct ItemFacts<'a> {
    /// Categories the item belongs to.
    pub categories: &'a [u32],
    /// Remaining and maximum durability, `None` for items without wear.
    pub durability: Option<(u32, u32)>,
}

/// Whitelist plus optional cards. All present parts must agree.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InlineFilter {
    whitelist: Vec<ItemId>,
    /// Items a rule picked out; replaces the whitelist and has no size limit.
    selected: Option<BTreeSet<ItemId>>,
    /// Inserted tag card, if any.
    pub tag_card: Option<TagCard>,
    /// Inserted wear card, if any.
    pub wear_card: Option<WearCard>,
}

impl InlineFilter {
    /// Adds an item; `false` when the whitelist is full.
    pub fn allow(&mut self, item: ItemId) -> bool {
        if self.whitelist.contains(&item) {
            return true;
        }
        if self.whitelist.len() >= INLINE_WHITELIST_MAX {
            return false;
        }
        self.whitelist.push(item);
        true
    }

    /// Passes exactly `items` (the result of a rule) instead of the whitelist.
    /// An empty set passes nothing.
    pub fn select(&mut self, items: impl IntoIterator<Item = ItemId>) {
        self.selected = Some(items.into_iter().collect());
    }

    /// Whether `item` passes. An empty whitelist passes every item, like an
    /// empty tag filter; a wear card stops items without durability.
    pub fn passes(&self, item: ItemId, facts: ItemFacts) -> bool {
        let listed = match &self.selected {
            Some(set) => set.contains(&item),
            None => self.whitelist.is_empty() || self.whitelist.contains(&item),
        };
        listed
            && self
                .tag_card
                .as_ref()
                .is_none_or(|c| c.passes(facts.categories))
            && self.wear_card.as_ref().is_none_or(|card| {
                facts
                    .durability
                    .is_some_and(|(left, top)| card.passes(left, top))
            })
    }

    /// Moves up to `max` passing items from `src` to `dst`. Whatever `dst`
    /// refuses goes back to `src`. Returns items moved.
    pub fn transfer(
        &self,
        src: &mut dyn ItemStore,
        dst: &mut dyn ItemStore,
        max: u32,
        facts: &dyn Fn(ItemId) -> ItemFacts<'static>,
    ) -> u32 {
        let Some(s) = src.take(max, &|i| self.passes(i, facts(i))) else {
            return 0;
        };
        let put = dst.give(s);
        if put < s.count {
            src.give(Stack {
                item: s.item,
                count: s.count - put,
            });
        }
        put
    }
}

/// Filter with a per-item count for each pass.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InlineRegulator {
    /// Whitelist and cards.
    pub filter: InlineFilter,
    per_pass: BTreeMap<ItemId, u32>,
}

impl InlineRegulator {
    /// Sets how many `item` pass at once (at least 1).
    pub fn set_count(&mut self, item: ItemId, n: u32) -> bool {
        (n >= 1).then(|| self.per_pass.insert(item, n)).is_some()
    }

    /// Items of `item` one pass lets through; unset items are limited only
    /// by the filter.
    pub fn count_for(&self, item: ItemId) -> Option<u32> {
        self.per_pass.get(&item).copied()
    }

    /// One pass from `src` to `dst`: the first passing stack, cut to its own
    /// count. Refused items go back to `src`. Returns the items moved.
    pub fn pass(
        &self,
        src: &mut dyn ItemStore,
        dst: &mut dyn ItemStore,
        facts: &dyn Fn(ItemId) -> ItemFacts<'static>,
    ) -> u32 {
        let Some(peek) = src.peek(&|i| self.filter.passes(i, facts(i))) else {
            return 0;
        };
        let n = self.count_for(peek.item).unwrap_or(u32::MAX);
        let item = peek.item;
        let Some(s) = src.take(n, &|i| i == item) else {
            return 0;
        };
        let put = dst.give(s);
        if put < s.count {
            src.give(Stack {
                item,
                count: s.count - put,
            });
        }
        put
    }
}

/// Hands items to its exit faces in turn: each exit takes its own share
/// (1 to 16) before the next gets a turn; a full exit is skipped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InlineSplitter {
    shares: Vec<u8>,
    cursor: usize,
    given: u32,
}

impl InlineSplitter {
    /// A splitter for exits with the given shares; `None` when a share is
    /// outside [`SHARE_RANGE`] or there are no exits.
    pub fn new(shares: Vec<u8>) -> Option<Self> {
        let ok = !shares.is_empty()
            && shares
                .iter()
                .all(|s| (SHARE_RANGE.0..=SHARE_RANGE.1).contains(s));
        ok.then_some(Self {
            shares,
            cursor: 0,
            given: 0,
        })
    }

    /// The exit now having its turn.
    pub fn current(&self) -> usize {
        self.cursor
    }

    /// Items the exit having its turn has already received, for saving.
    pub fn given(&self) -> u32 {
        self.given
    }

    /// Restores a saved turn; a turn that does not fit the shares is ignored.
    pub fn resume(&mut self, cursor: usize, given: u32) {
        if self
            .shares
            .get(cursor)
            .is_some_and(|&s| given < u32::from(s))
        {
            (self.cursor, self.given) = (cursor, given);
        }
    }

    fn advance(&mut self) {
        self.cursor = (self.cursor + 1) % self.shares.len();
        self.given = 0;
    }

    /// Moves up to `n` items of `stack`'s kind into `exits` (one store per
    /// exit face, same order as the shares). Returns items moved; the rest
    /// stays in the caller's hands.
    pub fn distribute(&mut self, stack: Stack, exits: &mut [&mut dyn ItemStore]) -> u32 {
        assert_eq!(exits.len(), self.shares.len(), "one store per exit");
        let mut left = stack.count;
        let mut refused = 0;
        while left > 0 && refused < exits.len() {
            let turn = u32::from(self.shares[self.cursor]) - self.given;
            let want = turn.min(left);
            let put = exits[self.cursor].give(Stack {
                item: stack.item,
                count: want,
            });
            left -= put;
            self.given += put;
            if put < want {
                refused += 1;
                self.advance();
            } else {
                refused = 0;
                if self.given >= u32::from(self.shares[self.cursor]) {
                    self.advance();
                }
            }
        }
        stack.count - left
    }
}

/// Why the recipe filter held an item back; shown to the player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecipeBlock {
    /// The machine has no current recipe.
    NoRecipe,
    /// The current recipe does not use the item.
    NotNeeded,
}

/// Lets through only what the downstream machine's current recipe uses.
pub fn recipe_filter(item: ItemId, recipe_inputs: &[ItemId]) -> Result<(), RecipeBlock> {
    if recipe_inputs.is_empty() {
        Err(RecipeBlock::NoRecipe)
    } else if recipe_inputs.contains(&item) {
        Ok(())
    } else {
        Err(RecipeBlock::NotNeeded)
    }
}
