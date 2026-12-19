//! Active supply ranks within each usable component. A disconnected supply
//! can never move power, but the last failed attempt still sets the wait.
use crate::Wait;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct Supplies {
    groups: BTreeMap<usize, BTreeSet<usize>>,
    // One maximum global rank per nonempty component. Only the last two
    // can matter when finding the final attempt outside the load's network.
    tails: BTreeSet<(usize, usize)>,
}

impl Supplies {
    pub(super) fn new(supplies: impl Iterator<Item = (usize, usize)>) -> Self {
        let mut active = Self::default();
        for (root, rank) in supplies {
            active.groups.entry(root).or_default().insert(rank);
        }
        for (&root, group) in &active.groups {
            active.tails.insert((*group.last().unwrap(), root));
        }
        active
    }

    pub(super) fn local(&self, root: usize) -> Option<&BTreeSet<usize>> {
        self.groups.get(&root)
    }

    pub(super) fn exhaust(&mut self, root: usize, rank: usize) {
        let group = self.groups.get_mut(&root).unwrap();
        group.remove(&rank);
        if self.tails.remove(&(rank, root)) {
            if let Some(&last) = group.last() {
                self.tails.insert((last, root));
            }
        }
    }

    pub(super) fn wait(&self, root: usize, local: Option<(usize, Wait)>) -> Wait {
        let remote = self.tails.iter().rev().find(|(_, other)| *other != root);
        if remote.map(|v| v.0) > local.map(|v| v.0) {
            Wait::NoPath
        } else {
            local.map_or(Wait::SourceShort, |v| v.1)
        }
    }
}
