//! Exact priority allocation on a single-source star with equal power requests.

use crate::{Allocation, Grid, LinkKind, LoadReq, LoadResult, Power, TermStatus, Wait};
use std::collections::BTreeMap;

/// Borrow the caller's scheduler. No grid owns a worker pool.
pub trait PageExecutor: Sync {
    /// Visit each `data.chunks_mut(page_size)` chunk exactly once, in any order.
    /// The callback receives the first element's index in `data`, not a page number.
    /// All callbacks must finish before this method returns.
    fn for_each<T: Send, F: Fn(usize, &mut [T]) + Sync + Send>(
        &self,
        data: &mut [T],
        page_size: usize,
        f: F,
    );

    /// Complete two independent jobs using the caller's existing budget.
    /// Serial hosts and existing executors need no extra scheduling support.
    fn join<A: Send, B: Send>(
        &self,
        left: impl FnOnce() -> A + Send,
        right: impl FnOnce() -> B + Send,
    ) -> (A, B) {
        (left(), right())
    }

    /// Build a dense result in index order, without a serial initialization pass.
    fn generate<T: Send, F: Fn(usize) -> T + Sync + Send>(
        &self,
        len: usize,
        _page_size: usize,
        f: F,
    ) -> Vec<T> {
        (0..len).map(f).collect()
    }
}

#[derive(Clone)]
struct Requests {
    first_seq: u32,
    last_seq: u32,
    count: Power,
}

#[derive(Clone, Default)]
struct Page {
    // Keyed by original link index. Only branches touched by this page need space.
    branches: BTreeMap<usize, Requests>,
    valid: bool,
    all_fit: bool,
    source_before: Power,
}

impl Page {
    fn collect(&mut self, grid: &Grid, links: &[usize], start: usize, loads: &[LoadReq], q: Power) {
        // Adjacent ports of the same electrical kind have the same capacity
        // and topology status. Check those once, retaining the per-load checks
        // and the sequence across disjoint runs on the same branch.
        let mut expected = start;
        for run in loads.chunk_by(|a, b| {
            a.port.node == b.port.node
                && a.port.tier == b.port.tier
                && a.port.width == b.port.width
                && a.min_tier == b.min_tier
        }) {
            let req = &run[0];
            if req.port.capacity() < q || grid.topology().load_status(req) != TermStatus::Ok {
                return;
            }
            let link = links[req.port.node];
            if link == usize::MAX {
                return;
            }
            let branch = self.branches.entry(link).or_insert(Requests {
                first_seq: req.port.seq,
                last_seq: req.port.seq,
                count: 0,
            });
            for load in run {
                if load.id != expected
                    || load.demand != q
                    || (branch.count != 0 && load.port.seq <= branch.last_seq)
                {
                    return;
                }
                branch.last_seq = load.port.seq;
                branch.count += 1;
                expected += 1;
            }
        }
        self.valid = true;
    }

    fn write(&self, links: &[usize], loads: &[LoadReq], out: &mut [LoadResult], q: Power) {
        let mut supply = self.source_before;
        // Dense IDs were verified during collection. Uncongested pages need
        // only the first ID and the page's grant boundary, no input rescan.
        if self.all_fit || supply == 0 {
            let start = loads[0].id;
            for (offset, result) in out.iter_mut().enumerate() {
                let approved = (offset as Power) < supply;
                *result = LoadResult {
                    id: start + offset,
                    granted: if approved { q } else { 0 },
                    wait: if approved {
                        Wait::None
                    } else {
                        Wait::SourceShort
                    },
                };
            }
            return;
        }
        let mut quotas = self.branches.clone();
        for (req, result) in loads.iter().zip(out) {
            let wait = if supply == 0 {
                Wait::SourceShort
            } else {
                let link = links[req.port.node];
                let remaining = &mut quotas.get_mut(&link).expect("branch counted").count;
                if *remaining == 0 {
                    Wait::Link(link)
                } else {
                    *remaining -= 1;
                    supply -= 1;
                    Wait::None
                }
            };
            *result = LoadResult {
                id: req.id,
                granted: if wait == Wait::None { q } else { 0 },
                wait,
            };
        }
    }
}

impl Grid {
    pub(crate) fn star_links(&self, q: Power) -> Option<Vec<usize>> {
        let spec = self.spec();
        if spec.sources.len() != 1
            || !spec.stores.is_empty()
            || self.topology().source_status[0] != TermStatus::Ok
            || spec.links.is_empty()
            || spec.links.len() + 1 != spec.nodes
        {
            return None;
        }
        let root = spec.sources[0].port.node;
        let mut links = vec![usize::MAX; spec.nodes];
        for (i, link) in spec.links.iter().enumerate() {
            let leaf = if link.a == root {
                link.b
            } else if link.b == root {
                link.a
            } else {
                return None;
            };
            if leaf == root
                || links[leaf] != usize::MAX
                || !matches!(link.kind, LinkKind::Cable { .. })
                || !self.topology().link_usable(link)
                || link.capacity % q != 0
            {
                return None;
            }
            links[leaf] = i;
        }
        Some(links)
    }

    /// Try a paged equivalent of [`Grid::dispatch`]. Callers must first check
    /// [`crate::Allocator::supports_flow_windows`]. Include every consumer for
    /// a single dispatch. Windows must exclude clients whose next event is unknown.
    /// Requests must be in priority order with dense IDs starting at zero.
    /// Fall back to the selected allocator on `None`, including when port
    /// sequences are not strictly increasing on each individual leaf.
    pub fn allocate_star<P: PageExecutor>(
        &self,
        loads: &[LoadReq],
        pool: &P,
        page_size: usize,
    ) -> Option<Allocation> {
        let q = loads.first().map_or(1, |req| req.demand);
        if page_size == 0 || q == 0 {
            return None;
        }
        let links = self.star_links(q)?;
        let source = &self.spec().sources[0];
        let available = self
            .source_available(0)
            .min(source.max_output)
            .min(source.port.capacity());
        if available % q != 0 {
            return None;
        }
        let mut pages = vec![Page::default(); loads.len().div_ceil(page_size)];
        pool.for_each(&mut pages, 1, |index, page| {
            let start = index * page_size;
            let end = start.saturating_add(page_size).min(loads.len());
            page[0].collect(self, &links, start, &loads[start..end], q);
        });

        let mut left = available / q;
        let mut link_used = vec![0; self.spec().links.len()];
        let mut last_seq = vec![None; link_used.len()];
        let mut partial = None;
        for (index, page) in pages.iter_mut().enumerate() {
            if !page.valid {
                return None;
            }
            // Branch prefix: the first 'count' requests on each branch in this
            // page fit, after accounting for grants to earlier pages.
            page.source_before = left;
            page.all_fit = true;
            let mut fits = 0;
            for (&link, branch) in &mut page.branches {
                if last_seq[link].is_some_and(|seq| seq >= branch.first_seq) {
                    return None;
                }
                last_seq[link] = Some(branch.last_seq);
                let room = (self.spec().links[link].capacity - link_used[link]) / q;
                page.all_fit &= branch.count <= room;
                branch.count = branch.count.min(room);
                fits += branch.count;
            }
            // Global prefix: at most one page can exhaust the source mid-grant.
            if left >= fits {
                for (&link, branch) in &page.branches {
                    link_used[link] += branch.count * q;
                }
            } else if left > 0 {
                partial = Some(index * page_size);
            }
            left = left.saturating_sub(fits);
        }
        let results = if pages.iter().all(|page| page.all_fit) {
            // With no branch cuts the entire result is one globally granted prefix.
            let granted = available / q - left;
            pool.generate(loads.len(), page_size, |id| {
                let ok = (id as u64) < granted;
                LoadResult {
                    id,
                    granted: if ok { q } else { 0 },
                    wait: if ok { Wait::None } else { Wait::SourceShort },
                }
            })
        } else {
            let mut results = vec![
                LoadResult {
                    id: 0,
                    granted: 0,
                    wait: Wait::None
                };
                loads.len()
            ];
            pool.for_each(&mut results, page_size, |start, out| {
                pages[start / page_size].write(&links, &loads[start..], out, q);
            });
            results
        };
        if let Some(start) = partial {
            // Only the cut page needs its actual interleaving to account for links.
            for result in results[start..].iter().take(page_size) {
                link_used[links[loads[result.id].port.node]] += result.granted;
            }
        }
        Some(Allocation {
            loads: results,
            source_out: vec![available - left * q],
            link_used,
            ..Default::default()
        })
    }
}
