//! Settings of a running tree: the entry filter of the root line and a limiter per segment.

use super::TreeLink;
use crate::net_tree::End;
use crate::ItemId;

impl TreeLink {
    /// Entry whitelist of the root line (and of its pump). Empty means no filter.
    /// Only the root takes a filter: an exit line that refused what its fork chose would block
    /// the fork, so exits are sorted with [`Self::set_list`] instead.
    pub fn set_root_filter(&mut self, list: Vec<ItemId>) {
        let root = self.root();
        if let Some(p) = &mut self.pump {
            p.whitelist = list.clone();
        }
        self.lines[root].whitelist = list;
    }

    /// Most of one item the far end of segment `segment` may hold, counting cargo in the line;
    /// `None` clears it. Segments are in `Tree.segments` order. A segment that ends at a target
    /// counts what the target holds; one that ends at a fork counts only its own cargo. A
    /// limited exit counts as busy for an item that hit its cap, so the fork sends it elsewhere.
    pub fn set_limit(&mut self, segment: usize, cap: Option<u32>) -> bool {
        match self.lines.get_mut(segment) {
            Some(line) => {
                line.limit = cap;
                true
            }
            None => false,
        }
    }

    /// Index among the target segments of segment `i`, when it ends at a target.
    pub(super) fn target_index(&self, i: usize) -> Option<usize> {
        matches!(self.segs[i].to, End::Target(_)).then(|| {
            self.segs[..i]
                .iter()
                .filter(|s| matches!(s.to, End::Target(_)))
                .count()
        })
    }

    /// Whether a limiter on segment `i` still lets one more `item` in.
    pub(super) fn has_room(&self, i: usize, item: ItemId) -> bool {
        let Some(cap) = self.lines[i].limit else {
            return true;
        };
        let held = self
            .target_index(i)
            .and_then(|k| {
                self.targets[k]
                    .read()
                    .unwrap_or_else(|e| e.into_inner())
                    .held(item)
            })
            .unwrap_or(0);
        cap > held.saturating_add(self.lines[i].cargo_of(item))
    }

    /// Like [`Self::set_list`] for a list composed from a sorter list, a filter pipe or a rule,
    /// with no length cap (long lists must be ascending). `[NOTHING]` closes the exit.
    pub fn set_exit_list(
        &mut self,
        fork: mw_world::BlockPos,
        exit: usize,
        list: Vec<ItemId>,
    ) -> bool {
        let Some((_, b)) = self.forks.iter().find(|f| f.0 == fork) else {
            return false;
        };
        let mut b = super::fork::lock(b);
        exit < b.free.len() && b.junction.set_list_up_to(exit, list, usize::MAX)
    }
}
