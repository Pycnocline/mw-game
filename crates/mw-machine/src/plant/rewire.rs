//! Only the opened link may change while borrowing a closed ring's grants.
//! Ordinary grid access, load edits and expired production windows revoke them.

use super::{parallel::Parallel, Plant};
use mw_power::{Link, PageExecutor, Power, Ring};

pub(super) struct Wiring {
    ring: Ring,
    missing: Option<(usize, Link)>,
    pending: bool,
}

impl Wiring {
    pub(super) fn closed(ring: Ring) -> Self {
        Self {
            ring,
            missing: None,
            pending: false,
        }
    }

    fn edit(&mut self, index: usize, link: Link, remove: bool) -> bool {
        if remove {
            if self.missing.is_some() || !self.ring.can_open(index) {
                return false;
            }
            self.missing = Some((index, link));
        } else if self.missing == Some((index, link)) {
            self.missing = None;
        } else {
            return false;
        }
        self.pending = true;
        true
    }

    pub(super) fn publish(
        &mut self,
        usage: &mut Vec<Power>,
        pool: &impl PageExecutor,
        size: usize,
    ) -> Result<(), &'static str> {
        if self.pending {
            self.ring
                .write_usage(self.missing.map(|m| m.0), usage, pool, size)?;
            self.pending = false;
        }
        Ok(())
    }
}

impl Parallel {
    fn cable_changed(&mut self, index: usize, link: Link, remove: bool) {
        if self.window.is_none()
            || self.exposed()
            || !self
                .wiring
                .as_mut()
                .is_some_and(|w| w.edit(index, link, remove))
        {
            self.grid_changed();
        }
    }
}

impl Plant {
    /// Remove one cable without renumbering nodes. Later link indices shift
    /// down. [Plant::flows] reflects the edit on the next settlement, including
    /// a zero-length advance. A failed edit leaves the current window intact.
    pub fn remove_cable(&mut self, index: usize) -> Result<Link, &'static str> {
        let link = self.grid.remove_cable(index)?;
        self.parallel.cable_changed(index, link, true);
        Ok(link)
    }

    /// Insert a cable at a stable position in dispatch order. Restoring the
    /// exact missing cable can keep the current production window. Other valid
    /// edits are applied and trigger a new decision at the next settlement.
    pub fn insert_cable(&mut self, index: usize, link: Link) -> Result<(), &'static str> {
        self.grid.insert_cable(index, link)?;
        self.parallel.cable_changed(index, link, false);
        Ok(())
    }
}
