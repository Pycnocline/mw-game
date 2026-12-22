//! The single fluid tank. Public through [`crate::store`].

use crate::watch::Watchers;
use crate::{Blocked, FluidId};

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
