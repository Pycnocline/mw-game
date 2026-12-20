//! 单电源星形网的增量分配。等额申请的全局优先序只有一个截止点。
//! 每页记录支路用量。截止点跨页时整页只加减摘要，部分授权时优先更新差量。

mod page;
use crate::{Allocation, Grid, LoadReq, LoadResult, PageExecutor, Power, Wait};
use page::{Branch, Input, Page};
use std::sync::{Arc, Weak};

/// 同一台工场反复分电所用的分支索引。无电池、单源、等额、任一支路的申请总量
/// 不超过其电缆和最窄端口容量时，即使端口重复，供电也只能在电源处受限。
#[derive(Default)]
pub struct StarDispatch {
    layout: Weak<()>,
    supply: Weak<()>,
    quantum: Power,
    links: Vec<usize>,
    pages: Vec<Page>,
    totals: Vec<Branch>,
    published: Weak<Allocation>,
    cutoff: usize,
}

impl StarDispatch {
    /// 在跳过本次索引更新且不能保证下次脏页完整时调用。
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// 在调用方已证明申请及次序均未变化时，检查供电条件和发布结果仍与上轮相同。
    pub fn current(&self, grid: &Grid, out: &Arc<Allocation>) -> bool {
        self.published.ptr_eq(&Arc::downgrade(out))
            && self.layout.ptr_eq(&grid.layout_token())
            && self.supply.ptr_eq(&grid.supply_token())
    }

    /// 返回已批准的申请数量并发布完整分配。调用方须确认分配器允许
    /// [按页分配](crate::Allocator::supports_scheduled_flow)，并传入全部负载。
    /// `page(i)` 返回该页的在制、待开工申请与脏标记。自上次成功更新后任一申请
    /// 可能改变（含同长度换序）就必须标脏。首次调用、换网和页数变化会自动重建。
    /// 忽略输入 id，依次为所有在制页、所有开工页赋予从零开始的连续 id。
    /// 无法证明等价时返回 `None` 并清空索引，不改 `out`，应回退至完整分配。
    pub fn update<'a>(
        &mut self,
        grid: &Grid,
        count: usize,
        page: impl Fn(usize) -> (&'a [LoadReq], &'a [LoadReq], bool) + Sync,
        out: &mut Arc<Allocation>,
        pool: &impl PageExecutor,
    ) -> Option<usize> {
        let result = self.allocate(grid, count, page, out, pool, false);
        if result.is_none() {
            self.clear();
        }
        result
    }

    /// 固定页内设备的 [Self::update]。每页的在制与开工申请可重新分组、换序，
    /// 仍须按约定标脏。两组拼接后的负载多重集（忽略 id）必须与上次成功时相同。
    /// 变更设备、功率或端口须先 [Self::clear] 或改调 [Self::update]。
    /// 首次调用、换网、页数或页内总数变化会自动重验所有容量。
    pub fn update_partition<'a>(
        &mut self,
        grid: &Grid,
        count: usize,
        page: impl Fn(usize) -> (&'a [LoadReq], &'a [LoadReq], bool) + Sync,
        out: &mut Arc<Allocation>,
        pool: &impl PageExecutor,
    ) -> Option<usize> {
        let result = self.allocate(grid, count, page, out, pool, true);
        if result.is_none() {
            self.clear();
        }
        result
    }

    fn allocate<'a>(
        &mut self,
        grid: &Grid,
        count: usize,
        page: impl Fn(usize) -> (&'a [LoadReq], &'a [LoadReq], bool) + Sync,
        out: &mut Arc<Allocation>,
        pool: &impl PageExecutor,
        fixed: bool,
    ) -> Option<usize> {
        let spec = grid.spec();
        let width = spec.links.len();
        if spec.sources.len() != 1 || width == 0 || width > super::PAGE || width + 1 != spec.nodes {
            return None;
        }
        let mut input = Vec::with_capacity(count);
        let mut len = 0usize;
        let mut running = 0usize;
        let mut q = None;
        for index in 0..count {
            let (active, pending, dirty) = page(index);
            let n = active.len().checked_add(pending.len())?;
            u32::try_from(n).ok()?;
            len = len.checked_add(n)?;
            running += active.len();
            if q.is_none() {
                q = active.first().or_else(|| pending.first()).map(|r| r.demand);
            }
            input.push(Input::new(active, pending, dirty));
        }
        let q = q.filter(|&q| q > 0)?;
        // 不能因大量空页而为每个历史设备编号分配整张支路表。
        if count.checked_mul(width)? > len.saturating_mul(4).max(4096) {
            return None;
        }
        let layout = grid.layout_token();
        let rebuild = !self.layout.ptr_eq(&layout)
            || self.quantum != q
            || self.pages.len() != count
            || (fixed
                && self
                    .pages
                    .iter()
                    .zip(&input)
                    .any(|(p, r)| p.len() != r.len()));
        if rebuild {
            // 此处校验整条支路能装下全部需求，故电缆容量不必是 q 的整倍数。
            self.links = grid.star_links(1)?;
            self.layout = layout;
            self.quantum = q;
            self.pages = (0..count).map(|_| Page::new(width)).collect();
            self.totals = spec
                .links
                .iter()
                .map(|link| Branch::new(link.capacity))
                .collect();
            self.published = Weak::new();
        }
        let source = spec.sources[0];
        let supply = grid
            .source_available(0)
            .min(source.max_output)
            .min(source.port.capacity());
        let cutoff = (supply / q).min(len as u64) as usize;

        let mut left = [cutoff.min(running), cutoff.saturating_sub(running)];
        let mut work = 0;
        for (p, row) in self.pages.iter_mut().zip(&mut input) {
            work += row.prepare(p, rebuild, fixed, &mut left);
            if row.changed() {
                p.subtract(&mut self.totals, row);
            }
        }
        let links = &self.links;
        let visit = |start: usize, part: &mut [Page]| {
            for (p, row) in part.iter_mut().zip(&input[start..]) {
                if row.changed() {
                    p.refresh(row, grid, links, q);
                }
            }
        };
        if work >= 4096 && count >= 4 {
            pool.for_each(&mut self.pages, 1, visit);
        } else {
            visit(0, &mut self.pages);
        }
        for (p, row) in self.pages.iter().zip(&input) {
            if row.changed() {
                p.add(&mut self.totals, row)?;
            }
        }
        for t in &self.totals {
            if t.requested.checked_mul(q)? > t.limit {
                return None;
            }
        }
        self.publish(out, len, cutoff);
        self.supply = grid.supply_token();
        Some(cutoff)
    }

    fn publish(&mut self, out: &mut Arc<Allocation>, len: usize, cutoff: usize) {
        let q = self.quantum;
        let reuse = self.published.ptr_eq(&Arc::downgrade(out));
        if reuse
            && self.cutoff == cutoff
            && out.loads.len() == len
            && self
                .totals
                .iter()
                .zip(&out.link_used)
                .all(|(a, &b)| a.granted * q == b)
        {
            return;
        }
        // 持有旧快照的读者不能看见后续修改。独占时只重写授权边界移动的区间。
        if !reuse || Arc::strong_count(out) != 1 {
            *out = Arc::default();
        }
        // 先丢掉自身的弱引用，避免独占分配仍因弱引用脱钩而重新申请 Arc。
        self.published = Weak::new();
        let data = Arc::make_mut(out);
        let result = |id| LoadResult {
            id,
            granted: if id < cutoff { q } else { 0 },
            wait: if id < cutoff {
                Wait::None
            } else {
                Wait::SourceShort
            },
        };
        data.loads.truncate(len);
        let end = self.cutoff.max(cutoff).min(data.loads.len());
        for i in self.cutoff.min(cutoff).min(end)..end {
            data.loads[i] = result(i);
        }
        data.loads.extend((data.loads.len()..len).map(result));
        data.source_out.clear();
        data.source_out.push(cutoff as u64 * q);
        data.link_used.clear();
        data.link_used
            .extend(self.totals.iter().map(|link| link.granted * q));
        self.cutoff = cutoff;
        self.published = Arc::downgrade(out);
    }
}
