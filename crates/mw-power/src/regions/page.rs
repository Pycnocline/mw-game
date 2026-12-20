//! 页内仅存实际接入的节点，页数乘全网节点数不会成为内存开销。
use super::tree::Tree;
use crate::{Grid, LoadReq, Power, TermStatus};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    Keep,
    Validate,
    Delta,
    Granted,
    Denied,
}

pub(super) struct Input<'a> {
    pub groups: [&'a [LoadReq]; 2],
    pub dirty: bool,
    approved: [usize; 2],
    action: Action,
}

impl<'a> Input<'a> {
    pub fn new(active: &'a [LoadReq], pending: &'a [LoadReq], dirty: bool) -> Self {
        Self {
            groups: [active, pending],
            dirty,
            approved: [0; 2],
            action: Action::Keep,
        }
    }

    fn lengths(&self) -> [usize; 2] {
        self.groups.map(<[LoadReq]>::len)
    }

    fn len(&self) -> usize {
        self.groups[0].len() + self.groups[1].len()
    }
}

struct Entry {
    node: usize,
    requested: u32,
    min_port: Power,
    granted: u32,
    previous: u32,
}

#[derive(Default)]
pub(super) struct Page {
    entries: Vec<Entry>,
    lengths: [usize; 2],
    approved: [usize; 2],
    valid: bool,
}

impl Page {
    pub fn prepare(
        &mut self,
        row: &mut Input<'_>,
        left: &mut [usize; 2],
        fixed: bool,
        tree: &mut Tree,
    ) -> usize {
        for (i, quota) in left.iter_mut().enumerate() {
            row.approved[i] = (*quota).min(row.groups[i].len());
            *quota -= row.approved[i];
        }
        row.dirty |= self.lengths != row.lengths();
        if !self.valid || self.lengths.iter().sum::<usize>() != row.len() || (row.dirty && !fixed) {
            row.action = Action::Validate;
            for e in &self.entries {
                tree.change(
                    e.node,
                    -i64::from(e.requested),
                    Power::MAX,
                    -i64::from(e.granted),
                );
            }
            return row.len();
        }
        let granted: usize = row.approved.iter().sum();
        let denied = row.len() - granted;
        if (granted.min(denied) == 0 && granted == self.approved.iter().sum())
            || (!row.dirty && self.approved == row.approved)
        {
            self.lengths = row.lengths();
            self.approved = row.approved;
            return 0;
        }
        let difference =
            self.approved[0].abs_diff(row.approved[0]) + self.approved[1].abs_diff(row.approved[1]);
        if !row.dirty && difference < granted.min(denied) {
            row.action = Action::Delta;
            difference
        } else if granted <= denied {
            row.action = Action::Granted;
            granted
        } else {
            row.action = Action::Denied;
            denied
        }
    }

    pub fn run(&mut self, row: &Input<'_>, grid: &Grid, q: Power) {
        if row.action == Action::Keep {
            return;
        }
        self.valid = if row.action == Action::Validate {
            self.collect(row, grid, q)
        } else {
            self.reassign(row).is_some()
        };
        self.lengths = row.lengths();
        self.approved = row.approved;
    }

    fn collect(&mut self, row: &Input<'_>, grid: &Grid, q: Power) -> bool {
        self.entries.clear();
        for (i, group) in row.groups.iter().enumerate() {
            for (index, r) in group.iter().enumerate() {
                if r.demand != q || grid.topology().load_status(r) != TermStatus::Ok {
                    return false;
                }
                let granted = u32::from(index < row.approved[i]);
                if let Some(e) = self.entries.last_mut().filter(|e| e.node == r.port.node) {
                    e.requested += 1;
                    e.granted += granted;
                    e.min_port = e.min_port.min(r.port.capacity());
                } else {
                    self.entries.push(Entry {
                        node: r.port.node,
                        requested: 1,
                        min_port: r.port.capacity(),
                        granted,
                        previous: 0,
                    });
                }
            }
        }
        self.entries.sort_unstable_by_key(|e| e.node);
        self.entries.dedup_by(|a, b| {
            if a.node != b.node {
                return false;
            }
            b.requested += a.requested;
            b.granted += a.granted;
            b.min_port = b.min_port.min(a.min_port);
            true
        });
        true
    }

    fn reassign(&mut self, row: &Input<'_>) -> Option<()> {
        for e in &mut self.entries {
            e.previous = e.granted;
            match row.action {
                Action::Granted => e.granted = 0,
                Action::Denied => e.granted = e.requested,
                _ => {}
            }
        }
        for (i, group) in row.groups.iter().enumerate() {
            let n = row.approved[i];
            let old = self.approved[i];
            let (slice, add) = match row.action {
                Action::Granted => (&group[..n], true),
                Action::Denied => (&group[n..], false),
                Action::Delta => (&group[n.min(old)..n.max(old)], n > old),
                _ => unreachable!(),
            };
            for run in slice.chunk_by(|a, b| a.port.node == b.port.node) {
                let index = self
                    .entries
                    .binary_search_by_key(&run[0].port.node, |e| e.node)
                    .ok()?;
                let e = &mut self.entries[index];
                let count = run.len() as u32;
                e.granted = if add {
                    e.granted.checked_add(count).filter(|&n| n <= e.requested)?
                } else {
                    e.granted.checked_sub(count)?
                };
            }
        }
        Some(())
    }

    pub fn commit(&self, row: &Input<'_>, tree: &mut Tree) -> Option<()> {
        if !self.valid {
            return None;
        }
        if row.action != Action::Keep {
            for e in &self.entries {
                if row.action == Action::Validate {
                    tree.change(e.node, e.requested.into(), e.min_port, e.granted.into());
                } else if e.granted != e.previous {
                    tree.change(
                        e.node,
                        0,
                        Power::MAX,
                        i64::from(e.granted) - i64::from(e.previous),
                    );
                }
            }
        }
        Some(())
    }
}
