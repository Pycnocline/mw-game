//! Chests and tanks, with the receive/give traits used by machine faces.

use crate::changes::Mark;
use crate::watch::Watchers;
use crate::{Blocked, FluidId, ItemId, Stack};

/// Something that can give and take items. `give` returns how many items
/// were accepted; the caller keeps the rest.
pub trait ItemStore: Send + Sync {
    fn give(&mut self, stack: Stack) -> u32;
    /// Removes up to `max` items from the first slot passing `filter`. A `take`
    /// that returns nothing must leave the store as it was: how often an idle line
    /// asks within one instant is not fixed.
    fn take(&mut self, max: u32, filter: &dyn Fn(ItemId) -> bool) -> Option<Stack>;
    /// Equivalent to `take(max, &|_| true)`. Stores may skip empty ranges.
    fn take_any(&mut self, max: u32) -> Option<Stack> {
        self.take(max, &|_| true)
    }
    /// Peek at what `take` would return, without changing anything.
    /// Look at what `take` would return. Stores that cannot tell say `None`.
    fn peek(&self, _filter: &dyn Fn(ItemId) -> bool) -> Option<Stack> {
        None
    }
    /// How many of `item` the store holds right now. Stores that cannot tell
    /// say `None`; a limiter then counts only the cargo already in the pipe.
    fn held(&self, _item: ItemId) -> Option<u32> {
        None
    }
    /// Items held and the most the store can hold, for stock signals. Stores
    /// that cannot tell say `None`.
    fn fill_level(&self) -> Option<(u32, u32)> {
        None
    }
}

/// Reserved item number for a slot that is occupied by something this crate
/// cannot carry. It takes up its slot, but `take` and `peek` pass it by.
pub const SEALED: ItemId = ItemId::MAX;

/// Fixed slot chest. Each slot holds one item kind up to `stack_limit`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chest {
    slots: Vec<Option<Stack>>,
    stack_limit: u32,
    /// Drawer cabinets: one kind occupies one slot.
    unique: bool,
    /// Reports changes of contents to a [`crate::changes::ChangeList`].
    pub(crate) mark: Mark,
}

impl Chest {
    pub fn new(slots: usize, stack_limit: u32) -> Self {
        Self {
            slots: vec![None; slots],
            stack_limit,
            unique: false,
            mark: Mark::default(),
        }
    }

    /// A drawer cabinet: one kind occupies at most one slot.
    pub fn with_unique_kind(mut self, unique: bool) -> Self {
        self.unique = unique;
        self
    }

    /// Takes over everything from `other` except its place on a change list, and
    /// does not report the change: whoever replaces the contents knows about it.
    pub fn replace(&mut self, other: Chest) {
        let mark = std::mem::take(&mut self.mark);
        *self = Chest { mark, ..other };
    }

    /// Whether one kind may occupy only one slot.
    pub fn is_unique_kind(&self) -> bool {
        self.unique
    }

    /// Most items one slot holds.
    pub fn stack_limit(&self) -> u32 {
        self.stack_limit
    }

    pub fn total(&self) -> u32 {
        self.slots.iter().flatten().map(|s| s.count).sum()
    }

    pub fn count_of(&self, item: ItemId) -> u32 {
        self.slots
            .iter()
            .flatten()
            .filter(|s| s.item == item)
            .map(|s| s.count)
            .sum()
    }

    pub fn slots(&self) -> &[Option<Stack>] {
        &self.slots
    }

    /// Overwrites slot `i`, for a window that edits the chest slot by slot.
    /// A count above the stack limit keeps the limit and the surplus is returned,
    /// as is the whole stack when `i` is out of range. Nothing is destroyed.
    pub fn set_slot(&mut self, i: usize, stack: Option<Stack>) -> Option<Stack> {
        let limit = self.stack_limit;
        let Some(slot) = self.slots.get_mut(i) else {
            return stack;
        };
        let Some(s) = stack.filter(|s| s.count > 0) else {
            if slot.take().is_some() {
                self.mark.touch();
            }
            return None;
        };
        let kept = s.count.min(limit);
        *slot = Some(Stack {
            item: s.item,
            count: kept,
        });
        self.mark.touch();
        (s.count > kept).then_some(Stack {
            item: s.item,
            count: s.count - kept,
        })
    }

    /// Room for `item`, counting partial stacks then empty slots.
    pub fn space_for(&self, item: ItemId) -> u32 {
        self.slots
            .iter()
            .map(|s| match s {
                Some(s) if s.item == item => self.stack_limit - s.count,
                None => self.stack_limit,
                _ => 0,
            })
            .sum()
    }
}

impl ItemStore for Chest {
    fn fill_level(&self) -> Option<(u32, u32)> {
        let slots = u32::try_from(self.slots.len()).unwrap_or(u32::MAX);
        Some((self.total(), slots.saturating_mul(self.stack_limit)))
    }

    fn held(&self, item: ItemId) -> Option<u32> {
        Some(self.count_of(item))
    }

    /// Tops up matching stacks first, then fills empty slots in index order.
    fn give(&mut self, stack: Stack) -> u32 {
        let mut left = stack.count;
        for s in self.slots.iter_mut().flatten() {
            if s.item == stack.item && left > 0 {
                let n = left.min(self.stack_limit - s.count);
                s.count += n;
                left -= n;
            }
        }
        let held = self.unique && self.slots.iter().flatten().any(|s| s.item == stack.item);
        for slot in self.slots.iter_mut().filter(|s| s.is_none() && !held) {
            if left == 0 {
                break;
            }
            let n = left.min(self.stack_limit);
            *slot = Some(Stack {
                item: stack.item,
                count: n,
            });
            left -= n;
            if self.unique {
                break;
            }
        }
        if left < stack.count {
            self.mark.touch();
        }
        stack.count - left
    }

    fn take(&mut self, max: u32, filter: &dyn Fn(ItemId) -> bool) -> Option<Stack> {
        let slot = self
            .slots
            .iter_mut()
            .find(|s| s.is_some_and(|s| s.item != SEALED && filter(s.item)))?;
        let s = slot.as_mut()?;
        let n = max.min(s.count);
        let out = Stack {
            item: s.item,
            count: n,
        };
        s.count -= n;
        if s.count == 0 {
            *slot = None;
        }
        if n > 0 {
            self.mark.touch();
        }
        (n > 0).then_some(out)
    }

    fn peek(&self, filter: &dyn Fn(ItemId) -> bool) -> Option<Stack> {
        self.slots
            .iter()
            .flatten()
            .find(|s| s.item != SEALED && filter(s.item))
            .copied()
    }
}

/// Single fluid tank in millilitres. An emptied tank forgets its fluid.
///
/// Every change of contents wakes the lines asleep on the tank, so change a tank
/// that is already wired through its methods. Assigning a new value over it would
/// drop the listeners; a clone starts without any.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tank {
    capacity: u32,
    fluid: Option<(FluidId, u32)>,
    watchers: Watchers,
}

impl Tank {
    pub fn new(capacity: u32) -> Self {
        Self {
            capacity,
            fluid: None,
            watchers: Watchers::default(),
        }
    }

    /// The list a line puts itself on to sleep until this tank changes.
    pub(crate) fn watchers(&self) -> &Watchers {
        &self.watchers
    }

    pub fn contents(&self) -> Option<(FluidId, u32)> {
        self.fluid
    }

    /// Most this tank can hold, in millilitres.
    pub fn capacity(&self) -> u32 {
        self.capacity
    }

    /// Puts the tank back to a saved state; anything over capacity is cut off.
    pub fn restore(&mut self, contents: Option<(FluidId, u32)>) {
        self.fluid = contents
            .map(|(f, a)| (f, a.min(self.capacity)))
            .filter(|c| c.1 > 0);
        self.watchers.ring();
    }

    pub fn amount(&self) -> u32 {
        self.fluid.map_or(0, |f| f.1)
    }

    pub fn space(&self) -> u32 {
        self.capacity - self.amount()
    }

    /// Accepts as much as fits. A different fluid is refused outright.
    pub fn fill(&mut self, fluid: FluidId, ml: u32) -> Result<u32, Blocked> {
        if self.fluid.is_some_and(|(f, _)| f != fluid) {
            return Err(Blocked::FluidMismatch);
        }
        let n = ml.min(self.space());
        if n > 0 {
            self.fluid = Some((fluid, self.amount() + n));
            self.watchers.ring();
        }
        Ok(n)
    }

    pub fn drain(&mut self, max: u32) -> Option<(FluidId, u32)> {
        let (f, a) = self.fluid?;
        let n = max.min(a);
        if n == 0 {
            return None;
        }
        self.fluid = (a > n).then_some((f, a - n));
        self.watchers.ring();
        Some((f, n))
    }
}

/// A source with nothing in it, for lines fed by a pump instead.
pub struct Nothing;

impl ItemStore for Nothing {
    fn give(&mut self, _: Stack) -> u32 {
        0
    }

    fn take(&mut self, _: u32, _: &dyn Fn(ItemId) -> bool) -> Option<Stack> {
        None
    }
}
