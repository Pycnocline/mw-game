//! 单电源径向网按末级分叉划区。区内汇总用量，干线累加下游差量。
//! 全局按在制、待开工顺序切分电源预算，不能证明仅受电源限制时逐项裁决。
mod limited;
mod page;
mod tree;

use crate::{Allocation, Grid, LoadReq, LoadResult, PageExecutor, Power, Wait};
use page::{Input, Page};
use std::sync::{Arc, Weak};
use tree::Tree;

/// 同一网络跨帧复用的区域索引，空间与节点数及各页实际涉及的节点数之和成正比。
#[derive(Default)]
pub struct RegionalGrid {
    layout: Weak<()>,
    tree: Tree,
    pages: Vec<Page>,
    quantum: Power,
    supply: Power,
    published: Weak<Allocation>,
    cutoff: usize,
    constrained: bool,
}

impl RegionalGrid {
    /// 末级供电区域数，区域之外的共用干线在上层统一核算。
    pub fn regions(&self) -> usize {
        self.tree.regions()
    }

    /// 最近一次分配中有线路变化的区域数。
    pub fn touched(&self) -> usize {
        self.tree.touched()
    }

    /// 是否需要按端口或线路余量逐请求判定。为真时不能跳过开工重排的复核。
    pub fn constrained(&self) -> bool {
        self.constrained
    }

    /// 若不能保证自上次更新以来的脏标记完整，则先清空索引。
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// 仅适用于允许按页分配的分配器。按所有在制页、所有开工页的顺序
    /// 从零重新编号。脏标记必须包含所有变更，含换序及分组变化。
    /// 返回批准前缀长度，出现端口或线路限流时返回 `usize::MAX`，须逐项读取。
    /// 不支持的配置返回 `None` 并清空索引，原输出不变，调用者应走通用分配。
    pub fn update<'a>(
        &mut self,
        grid: &Grid,
        count: usize,
        page: impl Fn(usize) -> (&'a [LoadReq], &'a [LoadReq], bool) + Sync,
        out: &mut Arc<Allocation>,
        pool: &impl PageExecutor,
    ) -> Option<usize> {
        self.update_inner(grid, count, page, out, pool, false)
    }

    /// 每页两组负载的多重集（忽略 id）与上次成功时相同，可标脏后换序或重分组。
    /// 变更设备、功率或端口时须调用 [Self::update]。返回约定同 [Self::update]。
    pub fn update_partition<'a>(
        &mut self,
        grid: &Grid,
        count: usize,
        page: impl Fn(usize) -> (&'a [LoadReq], &'a [LoadReq], bool) + Sync,
        out: &mut Arc<Allocation>,
        pool: &impl PageExecutor,
    ) -> Option<usize> {
        self.update_inner(grid, count, page, out, pool, true)
    }

    /// 在固定等额负载且全部支路足以同时满供时，仅上报授权变化。
    /// 回调按在制优先、设备号次序分派指定数量的授权，按节点提交增减的设备数。
    /// 端口、需求或接线变更须重新收集。返回空表示证明失效，输出不变。
    /// 回调执行后若计数不符，调用方应丢弃临时分配并重新收集。
    pub fn redistribute(
        &mut self,
        grid: &Grid,
        out: &mut Arc<Allocation>,
        distribute: impl FnOnce(usize, &mut dyn FnMut(usize, i32)),
    ) -> Option<usize> {
        if self.constrained
            || self.quantum == 0
            || !self.layout.ptr_eq(&grid.layout_token())
            || !self.published.ptr_eq(&Arc::downgrade(out))
        {
            return None;
        }
        let len = out.loads.len();
        let q = self.quantum;
        let source = grid.spec().sources[0];
        let supply = grid
            .source_available(0)
            .min(source.max_output)
            .min(source.port.capacity());
        let cutoff = (supply / q).min(len as u64) as usize;
        let mut total = Some(self.cutoff);
        distribute(cutoff, &mut |node, delta| {
            if delta != 0 {
                total = total.and_then(|t| {
                    self.tree.adjust(node, delta.into())?;
                    t.checked_add_signed(delta as isize)
                });
            }
        });
        if total != Some(cutoff) || !self.tree.settle(grid, q) {
            self.clear();
            return None;
        }
        // 原来的逐页分组已过期。切回逐请求接口时必须完整重建索引。
        self.pages.clear();
        self.supply = supply;
        self.publish(out, len, cutoff, true);
        self.published = Arc::downgrade(out);
        Some(cutoff)
    }

    fn update_inner<'a>(
        &mut self,
        grid: &Grid,
        count: usize,
        page: impl Fn(usize) -> (&'a [LoadReq], &'a [LoadReq], bool) + Sync,
        out: &mut Arc<Allocation>,
        pool: &impl PageExecutor,
        fixed: bool,
    ) -> Option<usize> {
        let result = if grid.topology().directed {
            None
        } else {
            self.allocate(grid, count, page, out, pool, fixed)
        };
        if result.is_none() {
            self.clear();
        }
        result
    }

    fn allocate<'a>(
        &mut self,
        grid: &Grid,
        count: usize,
        page: impl Fn(usize) -> (&'a [LoadReq], &'a [LoadReq], bool),
        out: &mut Arc<Allocation>,
        pool: &impl PageExecutor,
        fixed: bool,
    ) -> Option<usize> {
        let mut input = Vec::with_capacity(count);
        let mut len = 0usize;
        let mut running = 0usize;
        let mut quantum = None;
        for i in 0..count {
            let (active, pending, dirty) = page(i);
            let n = active.len().checked_add(pending.len())?;
            u32::try_from(n).ok()?;
            len = len.checked_add(n)?;
            running += active.len();
            if quantum.is_none() {
                quantum = active.first().or_else(|| pending.first()).map(|r| r.demand);
            }
            input.push(Input::new(active, pending, dirty));
        }
        i64::try_from(len).ok()?;
        let q = quantum.filter(|&q| q > 0)?;
        let layout = grid.layout_token();
        if !self.layout.ptr_eq(&layout) || self.pages.len() != count || self.quantum != q {
            self.tree = Tree::build(grid)?;
            self.layout = layout;
            self.pages = (0..count).map(|_| Page::default()).collect();
            self.quantum = q;
            self.published = Weak::new();
        }
        let source = grid.spec().sources[0];
        let supply = grid
            .source_available(0)
            .min(source.max_output)
            .min(source.port.capacity());
        let cutoff = (supply / q).min(len as u64) as usize;
        let mut left = [cutoff.min(running), cutoff.saturating_sub(running)];
        let mut work = 0;
        for (p, row) in self.pages.iter_mut().zip(&mut input) {
            work += p.prepare(row, &mut left, fixed, &mut self.tree);
        }
        let visit = |start: usize, pages: &mut [Page]| {
            for (p, row) in pages.iter_mut().zip(&input[start..]) {
                p.run(row, grid, q);
            }
        };
        if work >= 4096 && count >= 4 {
            pool.for_each(&mut self.pages, 1, visit);
        } else {
            visit(0, &mut self.pages);
        }
        for (p, row) in self.pages.iter().zip(&input) {
            p.commit(row, &mut self.tree)?;
        }
        let reuse = self.published.ptr_eq(&Arc::downgrade(out));
        let constrained = !self.tree.settle(grid, q);
        if constrained {
            if reuse && self.constrained && supply == self.supply && !input.iter().any(|r| r.dirty)
            {
                return Some(self.cutoff);
            }
            let (allocation, result) = limited::allocate(grid, &self.tree, &input, supply, q, len);
            let before = if reuse { out.link_used.as_slice() } else { &[] };
            self.tree.measure(before, &allocation.link_used);
            *out = Arc::new(allocation);
            self.cutoff = result;
        } else {
            self.publish(out, len, cutoff, reuse && !self.constrained);
        }
        self.supply = supply;
        self.constrained = constrained;
        self.published = Arc::downgrade(out);
        Some(self.cutoff)
    }

    fn publish(&mut self, out: &mut Arc<Allocation>, len: usize, cutoff: usize, reuse: bool) {
        if reuse && self.cutoff == cutoff && out.loads.len() == len && self.tree.unchanged() {
            return;
        }
        self.published = Weak::new();
        let before = self.constrained.then(|| Arc::clone(out));
        if !reuse {
            *out = Arc::new(Allocation {
                source_out: vec![0],
                link_used: vec![0; self.tree.edges()],
                ..Allocation::default()
            });
        }
        let q = self.quantum;
        let result = |id| LoadResult {
            id,
            granted: if id < cutoff { q } else { 0 },
            wait: if id < cutoff {
                Wait::None
            } else {
                Wait::SourceShort
            },
        };
        let data = Arc::make_mut(out);
        data.loads.truncate(len);
        let end = self.cutoff.max(cutoff).min(data.loads.len());
        for id in self.cutoff.min(cutoff).min(end)..end {
            data.loads[id] = result(id);
        }
        data.loads.extend((data.loads.len()..len).map(result));
        data.source_out[0] = cutoff as Power * q;
        self.tree.write(&mut data.link_used, q, !reuse);
        if let Some(old) = before {
            self.tree.measure(&old.link_used, &data.link_used);
        }
        self.cutoff = cutoff;
    }
}
