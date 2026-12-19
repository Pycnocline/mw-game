//! Reuse grants while one edge or one through-cable is missing.
//! Ordinary grid access, load edits and expired production windows revoke them.

use super::{parallel::Parallel, read_lock, Plant};
use mw_power::{Link, PageExecutor, Power, Ring};
use std::sync::{Arc, Weak};

#[derive(PartialEq, Clone, Copy)]
enum Gap {
    Edge(usize, Link),
    Block(usize, [usize; 2]),
}

pub(super) struct Wiring {
    ring: Ring,
    missing: Option<Gap>,
    published: Option<Gap>,
    spare: Vec<Power>,
}

impl Wiring {
    pub(super) fn closed(ring: Ring) -> Self {
        Self {
            ring,
            missing: None,
            published: None,
            spare: Vec::new(),
        }
    }

    fn edit(&mut self, index: usize, link: Link, remove: bool) -> bool {
        if remove {
            if self.missing.is_some() || !self.ring.can_open(index) {
                return false;
            }
            self.missing = Some(Gap::Edge(index, link));
        } else if self.missing == Some(Gap::Edge(index, link)) {
            self.missing = None;
        } else {
            return false;
        }
        true
    }

    pub(super) fn publish(
        &mut self,
        usage: &mut Vec<Power>,
        pool: &impl PageExecutor,
        size: usize,
    ) -> Result<(), &'static str> {
        if self.missing == self.published {
            return Ok(());
        }
        // Keep the original closed report. Restoring the same block can
        // return it by swapping buffers, without writing every edge again.
        if self.missing.is_none() || self.published.is_none() {
            std::mem::swap(usage, &mut self.spare);
        }
        match self.missing {
            Some(Gap::Block(_, edges)) => self.ring.write_unplugged(edges, usage, pool, size)?,
            Some(Gap::Edge(i, _)) => self.ring.write_usage(Some(i), usage, pool, size)?,
            None => {}
        }
        self.published = self.missing;
        Ok(())
    }
}

// A mutable machine guard may change the terminal. Recheck only touched
// machines on the next block edit. Untracked or external mutations revoke
// the layout, just as a new machine or a different plant would.
#[derive(Default)]
pub(super) struct Sites {
    key: Arc<()>,
    changed: Vec<(usize, usize)>,
}

impl Parallel {
    pub(super) fn publish_lines(
        &mut self,
        usage: &mut Vec<Power>,
        pool: &impl PageExecutor,
        size: usize,
    ) -> Result<(), &'static str> {
        if let Some(wiring) = &mut self.wiring {
            wiring.publish(usage, pool, size)?;
        }
        Ok(())
    }

    pub(super) fn step_dense(
        &mut self,
        d: super::window::Delta,
        usage: &mut Vec<Power>,
        pool: &impl PageExecutor,
        size: usize,
    ) -> Result<(), &'static str> {
        let rows = self
            .dense
            .as_mut()
            .expect("existing dense production window");
        if let Some(w) = &mut self.wiring {
            if w.missing.is_some() && w.missing != w.published {
                // An accepted cut changes the route, never the granted prefix.
                // Machine updates and the new line report are disjoint.
                return pool
                    .join(|| rows.step(d, pool, size), || w.publish(usage, pool, size))
                    .1;
            }
            w.publish(usage, pool, size)?;
        }
        rows.step(d, pool, size);
        Ok(())
    }

    // Reuse freshly collected requests to validate bulk inventory edits.
    // Idle or sparse machines remain subject to the explicit site check.
    pub(super) fn confirm_sites(&mut self, loads: &[mw_power::LoadReq]) {
        let Some(sites) = &mut self.sites else { return };
        sites.changed.retain(|&(id, expected)| {
            let req = &loads[id];
            if req.demand == 0 || req.port.node != expected {
                return true;
            }
            self.nodes[id] = Some(expected);
            false
        });
    }

    pub(super) fn edit_site(&mut self, index: usize) {
        if let Some(node) = self.nodes.get_mut(index) {
            if let Some(previous) = node.take() {
                if let Some(sites) = &mut self.sites {
                    sites.changed.push((index, previous));
                }
            }
        } else {
            self.sites = None;
        }
    }

    fn block_changed(&mut self, node: usize, edges: [usize; 2], remove: bool) {
        let gap = Gap::Block(node, edges);
        if self.window.is_some() && !self.exposed() {
            if let Some(w) = self.wiring.as_mut() {
                if w.missing == (!remove).then_some(gap) && w.ring.can_unplug(edges) {
                    w.missing = remove.then_some(gap);
                    return;
                }
            }
        }
        // The graph edit is valid even when its old allocation is not.
        self.grid_changed();
    }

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
    pub(crate) fn track_sites(&mut self) -> Weak<()> {
        let sites = self.parallel.sites.insert(Sites::default());
        Arc::downgrade(&sites.key)
    }

    pub(crate) fn sites_match(&mut self, token: &Weak<()>) -> bool {
        if self.parallel.exposed() {
            return false;
        }
        let state = &mut self.parallel;
        let Some(sites) = &mut state.sites else {
            return false;
        };
        if !token.ptr_eq(&Arc::downgrade(&sites.key)) {
            return false;
        }
        for &(id, node) in &sites.changed {
            if read_lock(&state.cells[id]).port.node != node {
                return false;
            }
            state.nodes[id] = Some(node);
        }
        sites.changed.clear();
        true
    }

    pub(crate) fn unplug_cable_block(&mut self, node: usize, edges: [usize; 2]) -> bool {
        if !self.grid.unplug_cable_block(node, edges) {
            return false;
        }
        self.parallel.block_changed(node, edges, true);
        true
    }

    pub(crate) fn restore_cable_block(&mut self, node: usize, edges: [usize; 2]) -> bool {
        if !self.grid.restore_cable_block(node, edges) {
            return false;
        }
        self.parallel.block_changed(node, edges, false);
        true
    }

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
