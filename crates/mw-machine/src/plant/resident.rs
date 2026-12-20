//! 单槽、无外接端口的连续生产窗口。每台机器保留自己的周期、库存界限与供电时长。
//! 只有共享电源、支路和端口均能证明固定优先前缀时才接管。其余走通用逐事件路径。
mod page;
use super::{parallel::Cell, write_lock, Plant};
use mw_power::{PageExecutor, SourceKind, StarDispatch};
use page::Page;
use std::sync::{OnceLock, Weak};

pub(super) const WIDTH: usize = 256;
const BLOCK: usize = 32;
const PARALLEL_PAGES: usize = 64;

pub(super) struct Resident {
    pages: Vec<Page>,
    dispatch: StarDispatch,
    supply: Weak<()>,
    layout: Weak<()>,
    // 从本窗口开头起计的保守库存、序号和能耗上限。不在边界时推测下一单。
    start: u64,
    bound: u64,
    elapsed: u64,
    next: u64,
    full: bool,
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
        let spec = p.grid.spec();
        if spec.sources.len() != 1
            || spec.sources[0].kind != SourceKind::Free
            || !spec.stores.is_empty()
            || spec.links.is_empty()
            || spec.links.len() + 1 != spec.nodes
        {
            return None;
        }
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
            supply: Weak::new(),
            layout: p.grid.layout_token(),
            dispatch: StarDispatch::default(),
            published: OnceLock::new(),
        })
    }

    pub(super) fn small(&self) -> bool {
        self.pages.len() < PARALLEL_PAGES
    }

    pub(super) fn short(&self, plant: &Plant, ms: u64) -> bool {
        self.valid(plant, ms)
            && self.supply.ptr_eq(&plant.grid.supply_token())
            && ms < self.next - self.elapsed
    }

    fn valid(&self, plant: &Plant, ms: u64) -> bool {
        !plant.parallel.exposed()
            && self.layout.ptr_eq(&plant.grid.layout_token())
            && ms < self.bound - (plant.now - self.start)
    }

    fn allocate(&mut self, p: &mut Plant, pool: &impl PageExecutor) -> bool {
        let elapsed = std::mem::take(&mut self.elapsed);
        let full = self.full;
        visit(&mut self.pages, pool, |pages| {
            for page in pages {
                page.prepare(elapsed, full);
            }
        });
        let pages = &self.pages;
        let Some(limit) = self.dispatch.update_partition(
            &p.grid,
            pages.len(),
            |i| {
                let page = &pages[i];
                (&page.running, &page.starts, page.dirty)
            },
            &mut p.flows,
            pool,
        ) else {
            return false;
        };
        self.full = limit == p.next_id;
        let active = self
            .pages
            .iter()
            .map(|page| page.running.len())
            .sum::<usize>();
        let mut left = [active.min(limit), limit.saturating_sub(active)];
        for page in &mut self.pages {
            page.grant = [
                left[0].min(page.running.len()),
                left[1].min(page.starts.len()),
            ];
            left[0] -= page.grant[0];
            left[1] -= page.grant[1];
        }
        visit(&mut self.pages, pool, |pages| {
            for page in pages {
                page.apply();
            }
        });
        self.next = if self.full {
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
        self.published.take();
        loop {
            if self.elapsed == self.next || !self.supply.ptr_eq(&p.grid.supply_token()) {
                if !self.allocate(p, pool) {
                    return false;
                }
                phase("industry.solve");
            }
            let dt = (target - p.now).min(self.next - self.elapsed);
            self.elapsed += dt;
            p.now += dt;
            phase("industry.advance");
            if self.elapsed < self.next {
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
