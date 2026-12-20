//! Bulk barrel rules: one item kind per barrel, expander rings, the overflow
//! void kit, and sealing a barrel with its contents into a carried item.
//!
//! All counts are whole items. The overflow void kit is the one place cargo is
//! destroyed on purpose, and every destroyed item is counted in
//! [`Barrel::destroyed`] so nothing disappears unrecorded.

use crate::store::ItemStore;
use crate::{Blocked, ItemId, Stack};

/// Items a barrel holds with no expander.
pub const BASE_CAPACITY: u32 = 4_096;
/// Items added by each expander ring.
pub const EXPANDER_ITEMS: u32 = 4_096;
/// Most expander rings one barrel takes.
pub const MAX_EXPANDERS: u8 = 4;
/// Sealed barrels a player may carry at once.
pub const MAX_CARRIED: u32 = 1;

/// Why a barrel upgrade or setting was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarrelError {
    /// Already at [`MAX_EXPANDERS`] rings.
    TooManyExpanders,
    /// The barrel holds nothing (or a different kind), so there is no kind to confirm.
    KindMismatch,
    /// A void kit is already fitted.
    VoidAlreadyFitted,
}

/// Overflow void kit state. Fitted once per barrel and bound to one kind.
///
/// It works for barrels, drawer cabinets, single-item and single-fluid stores,
/// so the kind is a plain `u32` id the caller interprets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OverflowVoid {
    confirmed: Option<u32>,
}

impl OverflowVoid {
    /// Fits the kit after the player confirmed `kind` once.
    pub fn fit(&mut self, kind: u32) -> Result<(), BarrelError> {
        if self.confirmed.is_some() {
            return Err(BarrelError::VoidAlreadyFitted);
        }
        self.confirmed = Some(kind);
        Ok(())
    }

    /// Removes the kit and its confirmation.
    pub fn remove(&mut self) {
        self.confirmed = None;
    }

    /// The kind the player confirmed, if a kit is fitted.
    pub fn confirmed(&self) -> Option<u32> {
        self.confirmed
    }

    /// Splits `incoming` into (kept, destroyed) for a store with `room` left.
    /// Without a kit, or for a kind other than the confirmed one, nothing is destroyed.
    pub fn split(&self, kind: u32, incoming: u32, room: u32) -> (u32, u32) {
        let kept = incoming.min(room);
        if self.confirmed == Some(kind) {
            (kept, incoming - kept)
        } else {
            (kept, 0)
        }
    }
}

/// A barrel: one item kind, up to 4,096 items plus 4,096 per expander ring.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Barrel {
    kind: Option<ItemId>,
    count: u32,
    expanders: u8,
    lock_open: bool,
    /// The void kit slot.
    pub void_kit: OverflowVoid,
    /// Name shown on the front, set by a label plate.
    pub label: Option<String>,
    destroyed: u64,
}

/// A barrel sealed with its contents by the carry hook.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SealedBarrel(Barrel);

impl Barrel {
    /// An empty barrel with the kind lock on.
    pub fn new() -> Self {
        Self::default()
    }

    /// Items it can hold now.
    pub fn capacity(&self) -> u32 {
        BASE_CAPACITY + EXPANDER_ITEMS * u32::from(self.expanders)
    }

    /// The item kind it holds or is locked to.
    pub fn kind(&self) -> Option<ItemId> {
        self.kind
    }

    /// Items inside.
    pub fn count(&self) -> u32 {
        self.count
    }

    /// Expander rings fitted.
    pub fn expanders(&self) -> u8 {
        self.expanders
    }

    /// Total items destroyed by the void kit so far.
    pub fn destroyed(&self) -> u64 {
        self.destroyed
    }

    /// Whether the kind lock is off.
    pub fn lock_open(&self) -> bool {
        self.lock_open
    }

    /// Fits one expander ring.
    pub fn add_expander(&mut self) -> Result<(), BarrelError> {
        if self.expanders >= MAX_EXPANDERS {
            return Err(BarrelError::TooManyExpanders);
        }
        self.expanders += 1;
        Ok(())
    }

    /// Turns the kind lock off or on. With the lock on, an emptied barrel keeps
    /// its kind; with it off, an empty barrel forgets the kind and takes any.
    pub fn set_lock_open(&mut self, open: bool) {
        self.lock_open = open;
        self.forget_if_free();
    }

    /// Fits the void kit, confirming the kind the barrel holds now.
    pub fn fit_void(&mut self, confirm: ItemId) -> Result<(), BarrelError> {
        if self.kind != Some(confirm) {
            return Err(BarrelError::KindMismatch);
        }
        self.void_kit.fit(confirm)
    }

    /// Room left for `item`, zero for another kind.
    pub fn room_for(&self, item: ItemId) -> u32 {
        match self.kind {
            Some(k) if k != item => 0,
            _ => self.capacity() - self.count,
        }
    }

    /// Puts items in. With a void kit confirmed for this kind, the surplus is
    /// destroyed and counted. Returns how many items the barrel consumed.
    pub fn insert(&mut self, item: ItemId, n: u32) -> u32 {
        if self.kind.is_some_and(|k| k != item) {
            return 0;
        }
        let (kept, lost) = self.void_kit.split(item, n, self.room_for(item));
        if kept > 0 {
            self.kind = Some(item);
            self.count += kept;
        }
        self.destroyed += u64::from(lost);
        kept + lost
    }

    /// Takes up to `max` items out.
    pub fn extract(&mut self, max: u32) -> Option<Stack> {
        let item = self.kind?;
        let n = max.min(self.count);
        if n == 0 {
            return None;
        }
        self.count -= n;
        self.forget_if_free();
        Some(Stack { item, count: n })
    }

    fn forget_if_free(&mut self) {
        if self.count == 0 && self.lock_open {
            self.kind = None;
            self.void_kit.remove();
        }
    }

    /// Seals the barrel with everything in it, for the carry hook.
    pub fn seal(self) -> SealedBarrel {
        SealedBarrel(self)
    }
}

impl SealedBarrel {
    /// Items inside the sealed barrel.
    pub fn count(&self) -> u32 {
        self.0.count
    }

    /// Places it again, with contents, rings, lock, kit and label unchanged.
    pub fn place(self) -> Barrel {
        self.0
    }
}

impl ItemStore for Barrel {
    fn give(&mut self, stack: Stack) -> u32 {
        self.insert(stack.item, stack.count)
    }

    fn take(&mut self, max: u32, filter: &dyn Fn(ItemId) -> bool) -> Option<Stack> {
        if !filter(self.kind?) {
            return None;
        }
        self.extract(max)
    }

    fn peek(&self, filter: &dyn Fn(ItemId) -> bool) -> Option<Stack> {
        let item = self.kind.filter(|&k| filter(k))?;
        (self.count > 0).then_some(Stack {
            item,
            count: self.count,
        })
    }
}

/// What carrying sealed barrels does to the player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CarryState {
    /// Sealed barrels held.
    pub held: u32,
}

impl CarryState {
    /// Sprinting is blocked while holding any.
    pub fn can_sprint(&self) -> bool {
        self.held == 0
    }

    /// Picks one more up, or says why not.
    pub fn pick_up(&mut self) -> Result<(), Blocked> {
        if self.held >= MAX_CARRIED {
            return Err(Blocked::ReceiverFull);
        }
        self.held += 1;
        Ok(())
    }
}
