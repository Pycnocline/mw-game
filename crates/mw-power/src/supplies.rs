//! Active supply ranks within each usable component. A disconnected supply
//! can never move power, but the last failed attempt still sets the wait.
use crate::Wait;
use std::collections::BTreeSet;

const NONE: usize = usize::MAX;

#[derive(Clone, Copy)]
struct Group {
    first: usize,
    last: usize,
}

#[derive(Clone, Copy)]
struct Neighbors {
    prev: usize,
    next: usize,
}

/// Ranks arrive once, in priority order, and can only be removed. Keep
/// per-component lists in two dense arrays, including single-source islands.
pub(super) struct Supplies {
    groups: Vec<Group>,
    ranks: Vec<Neighbors>,
    nonempty: usize,
    // Only needed to compare a concrete local bottleneck against a remote
    // failure. The common success and source-short cases need no ordered set.
    tails: Option<BTreeSet<(usize, usize)>>,
}

impl Supplies {
    pub(super) fn new(nodes: usize, count: usize) -> Self {
        Self {
            groups: vec![
                Group {
                    first: NONE,
                    last: NONE
                };
                nodes
            ],
            ranks: vec![
                Neighbors {
                    prev: NONE,
                    next: NONE
                };
                count
            ],
            nonempty: 0,
            tails: None,
        }
    }

    pub(super) fn append(&mut self, root: usize, rank: usize) {
        let group = &mut self.groups[root];
        if group.last == NONE {
            group.first = rank;
            self.nonempty += 1;
        } else {
            debug_assert!(group.last < rank);
            self.ranks[group.last].next = rank;
            self.ranks[rank].prev = group.last;
        }
        group.last = rank;
    }

    pub(super) fn local(&self, root: usize) -> impl Iterator<Item = usize> + '_ {
        let mut rank = self.groups[root].first;
        std::iter::from_fn(move || {
            if rank == NONE {
                return None;
            }
            let current = rank;
            rank = self.ranks[current].next;
            Some(current)
        })
    }

    pub(super) fn reversed(&self, root: usize) -> impl Iterator<Item = usize> + '_ {
        let mut rank = self.groups[root].last;
        std::iter::from_fn(move || {
            if rank == NONE {
                return None;
            }
            let current = rank;
            rank = self.ranks[current].prev;
            Some(current)
        })
    }

    pub(super) fn single(&self, root: usize) -> bool {
        let group = self.groups[root];
        group.first != NONE && group.first == group.last
    }

    pub(super) fn exhaust(&mut self, root: usize, rank: usize) {
        let group = &mut self.groups[root];
        let Neighbors { prev, next } = self.ranks[rank];
        if prev == NONE {
            group.first = next;
        } else {
            self.ranks[prev].next = next;
        }
        if next == NONE {
            group.last = prev;
            if let Some(tails) = &mut self.tails {
                tails.remove(&(rank, root));
                if prev != NONE {
                    tails.insert((prev, root));
                }
            }
        } else {
            self.ranks[next].prev = prev;
        }
        if group.first == NONE {
            self.nonempty -= 1;
        }
    }

    pub(super) fn wait(&mut self, root: usize, local: Option<(usize, Wait)>) -> Wait {
        if self.nonempty == usize::from(self.groups[root].first != NONE) {
            return local.map_or(Wait::SourceShort, |v| v.1);
        }
        let Some((rank, reason)) = local else {
            return Wait::NoPath;
        };
        let tails = self.tails.get_or_insert_with(|| {
            self.groups
                .iter()
                .enumerate()
                .filter_map(|(root, g)| (g.last != NONE).then_some((g.last, root)))
                .collect()
        });
        // Only the last two maxima can matter when excluding one component.
        let remote = tails.iter().rev().find(|(_, other)| *other != root);
        if remote.is_some_and(|&(r, _)| r > rank) {
            Wait::NoPath
        } else {
            reason
        }
    }
}
