//! The remote port and the locator chip.

use crate::{Cell, FluidId, ItemId};

/// Most items a remote port moves per window.
pub const REMOTE_ITEMS: u32 = 32;
/// Most millilitres a remote port moves per window.
pub const REMOTE_FLUID_ML: u32 = 4_000;

/// Where a locator chip points. A chip only locates; it grants nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Locator {
    /// Target entity id.
    pub entity: u64,
    /// Zone the target is in.
    pub zone: u32,
    /// Cell of the target.
    pub cell: Cell,
    /// Face of the target the port connects to (0 to 5).
    pub face: u8,
}

/// Why a remote port could not bind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BindError {
    /// The player has no access to the target; the chip does not confer it.
    NotAuthorized,
    /// The face number is not 0 to 5.
    BadFace,
}

/// A remote port bound to one target, with a per-window budget.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemotePort {
    target: Locator,
    window_ms: u64,
    window: u64,
    items: u32,
    fluid_ml: u32,
}

impl RemotePort {
    /// Binds to the chip's target. `authorized` is the caller's own access
    /// check for the target; `window_ms` is the window length (not fixed by
    /// the design yet) and must be above zero.
    pub fn bind(chip: Locator, authorized: bool, window_ms: u64) -> Result<Self, BindError> {
        if chip.face > 5 {
            return Err(BindError::BadFace);
        }
        if !authorized {
            return Err(BindError::NotAuthorized);
        }
        Ok(Self {
            target: chip,
            window_ms: window_ms.max(1),
            window: 0,
            items: 0,
            fluid_ml: 0,
        })
    }

    /// The bound target.
    pub fn target(&self) -> Locator {
        self.target
    }

    fn roll(&mut self, now_ms: u64) {
        let w = now_ms / self.window_ms;
        if w != self.window {
            self.window = w;
            self.items = 0;
            self.fluid_ml = 0;
        }
    }

    /// Grants up to `want` items of `_item` in the window containing `now_ms`.
    pub fn take_items(&mut self, now_ms: u64, _item: ItemId, want: u32) -> u32 {
        self.roll(now_ms);
        let n = want.min(REMOTE_ITEMS - self.items);
        self.items += n;
        n
    }

    /// Grants up to `want` millilitres of `_fluid` in the window containing `now_ms`.
    pub fn take_fluid(&mut self, now_ms: u64, _fluid: FluidId, want: u32) -> u32 {
        self.roll(now_ms);
        let n = want.min(REMOTE_FLUID_ML - self.fluid_ml);
        self.fluid_ml += n;
        n
    }
}
