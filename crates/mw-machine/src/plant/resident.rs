//! 单槽、无外接端口的连续生产窗口。每台机器保留自己的周期、库存界限与供电时长。
//! 电气分区独立于机器页。不能证明授权及流量等价时回到通用逐事件路径。
mod district;
mod forest;
mod page;
use super::{parallel::Cell, write_lock, Plant};
use district::Dispatch;
pub use district::DistrictStats;
use mw_power::PageExecutor;
pub(super) use page::{Page, Snapshot};
use std::sync::{Arc, OnceLock, Weak};

pub(super) const WIDTH: usize = 256;
const BLOCK: usize = 32;
const PARALLEL_PAGES: usize = 64;

pub(super) struct Resident {
    pub(super) pages: Vec<Page>,
    dispatch: Dispatch,
    pub(super) controls: Arc<()>,
    supply: Weak<()>,
    layout: Weak<()>,
    // 从本窗口开头起计的保守库存、序号和能耗上限。不在边界时推测下一单。
    start: u64,
    bound: u64,
    pub(super) elapsed: u64,
    next: u64,
    full: bool,
    stable_prefix: bool,
    reorder: bool,
    published: OnceLock<Vec<OnceLock<()>>>,
}

// 每行只做少量整数运算。短表两次全池屏障的成本高于在当前线程连续扫描。
fn visit(pages: &mut [Page], pool: &impl PageExecutor, f: impl Fn(&mut [Page]) + Sync + Send) {
    if pages.len() < PARALLEL_PAGES {
        f(pages);
    } else {
        pool.for_each(pages, 1, |_, page| f(page));
    }
}

impl Resident {
    fn build(p: &Plant, pool: &impl PageExecutor) -> Option<Self> {
        let cells = &p.parallel.cells;
        if cells.len() < 1024
            || cells.len() != p.next_id
            || !p.clients.is_empty()
            || p.parallel.exposed()
            || !p.allocator.supports_flow_windows()
            || !p.allocator.supports_scheduled_flow()
        {
            return None;
        }
        let dispatch = Dispatch::build(p)?;
        let pages: Vec<_> = pool
            .generate(cells.len().div_ceil(WIDTH), 1, |i| {
                Page::collect(
                    i * WIDTH,
                    &cells[i * WIDTH..cells.len().min((i + 1) * WIDTH)],
                )
            })
            .into_iter()
            .collect::<Option<_>>()?;
        Some(Self {
            bound: pages.iter().map(|p| p.bound).min()?,
            start: p.now,
            elapsed: 0,
            next: 0,
            pages,
            full: false,
            stable_prefix: false,
            reorder: false,
            supply: Weak::new(),
            layout: p.grid.layout_token(),
            dispatch,
            controls: Arc::new(()),
            published: OnceLock::new(),
        })
    }

    pub(super) fn small(&self) -> bool {
        self.pages.len() < PARALLEL_PAGES
    }

    pub(super) fn short(&self, plant: &Plant, ms: u64) -> bool {
        self.valid(plant, ms)
            && !self.reorder
            && (plant.grid.same_layout(&self.layout)
                || (self.full && self.dispatch.local_edit(plant)))
            && plant.grid.same_supply(&self.supply)
            && ms < self.next - self.elapsed
    }

    fn valid(&self, plant: &Plant, ms: u64) -> bool {
        !plant.parallel.exposed()
            && !plant.ports.is_flushed()
            && ms < self.bound - (plant.now - self.start)
    }

    fn allocate(&mut self, p: &mut Plant, pool: &impl PageExecutor, ms: u64) -> bool {
        let elapsed = std::mem::take(&mut self.elapsed);
        // 上一段的在制机器都能原位续批，跨过的每次完工都已重新开工。
        let full = self.full || self.stable_prefix;
        Arc::make_mut(&mut self.controls);
        let limit = if let Some(limit) =
            self.dispatch
                .redistribute(p, &mut self.pages, pool, elapsed, full)
        {
            limit
        } else {
            visit(&mut self.pages, pool, |pages| {
                for page in pages {
                    page.prepare(elapsed, full, false);
                }
            });
            let Some(limit) = self.dispatch.update(p, &self.pages, pool, ms) else {
                return false;
            };
            self.apply(p, limit, pool);
            limit
        };
        self.full = limit == p.next_id;
        // 局部过载时，刚开工的设备下一次申请会移到在制队列。
        // 本时刻保留原始授权顺序，下一次求解再按新顺序发布逐项等待原因。
        self.reorder = limit == usize::MAX && self.pages.iter().any(|page| page.changed);
        self.stable_prefix = !self.full && self.dispatch.stable_prefix(&self.pages, limit);
        self.next = if self.full || self.stable_prefix {
            u64::MAX
        } else {
            self.pages.iter().map(|p| p.next).min().unwrap()
        };
        self.supply = p.grid.supply_token();
        true
    }

    fn advance(
        &mut self,
        p: &mut Plant,
        target: u64,
        pool: &impl PageExecutor,
        phase: &mut impl FnMut(&'static str),
    ) -> bool {
        if !self.valid(p, target - p.now) {
            return false;
        }
        self.dispatch.reset_stats();
        if !p.grid.same_layout(&self.layout) {
            if !self.full || !p.grid.same_supply(&self.supply) || !self.dispatch.rewire(p, pool) {
                return false;
            }
            self.layout = p.grid.layout_token();
            phase("industry.solve");
        }
        let fresh = !self.full;
        self.published.take();
        loop {
            if self.reorder || self.elapsed == self.next || !p.grid.same_supply(&self.supply) {
                if !self.allocate(p, pool, target - p.now) {
                    return false;
                }
                phase("industry.solve");
            } else if !self.dispatch.settle(p, target - p.now) {
                return false;
            }
            let dt = (target - p.now).min(self.next - self.elapsed);
            self.elapsed += dt;
            p.now += dt;
            let at = (fresh || dt > 0).then_some(p.now - self.start);
            self.dispatch.finish(p, &self.pages, at);
            phase("industry.advance");
            if self.elapsed < self.next && (dt == 0 || !self.reorder) {
                return true;
            }
        }
    }

    #[inline]
    pub(super) fn read(&self, id: usize, items: (u32, u32)) -> Option<super::ProductionRow> {
        self.pages[id / WIDTH].read(id % WIDTH, self.elapsed, items)
    }

    pub(super) fn read_into(
        &self,
        base: usize,
        items: (u32, u32),
        rows: &mut [super::ProductionRow],
    ) -> bool {
        self.pages[base / WIDTH].read_into(self.elapsed, items, rows)
    }

    fn publish(&self, id: usize, cells: &[Cell]) {
        let flags = self.published.get_or_init(|| {
            (0..cells.len().div_ceil(BLOCK))
                .map(|_| OnceLock::new())
                .collect()
        });
        let block = id / BLOCK;
        flags[block].get_or_init(|| {
            let first = block * BLOCK;
            for (j, cell) in cells[first..].iter().take(BLOCK).enumerate() {
                self.pages[first / WIDTH].publish(
                    first % WIDTH + j,
                    self.elapsed,
                    &mut write_lock(cell),
                );
            }
        });
    }
}

impl Plant {
    pub(super) fn publish_resident(&self, id: usize) {
        if let Some(r) = &self.resident {
            r.publish(id, &self.parallel.cells);
        }
    }

    pub(super) fn close_resident(&mut self) {
        if let Some(r) = self.resident.take() {
            for i in (0..self.parallel.cells.len()).step_by(BLOCK) {
                r.publish(i, &self.parallel.cells);
            }
            self.live.invalidate();
            self.live.probe_ms = 0;
        }
    }

    pub(super) fn advance_resident(
        &mut self,
        target: u64,
        pool: &impl PageExecutor,
        phase: &mut impl FnMut(&'static str),
    ) -> bool {
        if self.resident.is_none() && self.now >= self.live.probe_ms {
            // 失败时每游戏秒至多重试一次。新排入的订单和退出连续窗口可提前唤醒。
            self.live.probe_ms = self.now.saturating_add(1000);
            self.resident = Resident::build(self, pool);
        }
        let Some(mut r) = self.resident.take() else {
            return false;
        };
        let ok = r.advance(self, target, pool, phase);
        if !ok && r.supply.ptr_eq(&Weak::new()) {
            return false;
        }
        self.resident = Some(r);
        if !ok {
            self.close_resident();
        }
        ok
    }
}
