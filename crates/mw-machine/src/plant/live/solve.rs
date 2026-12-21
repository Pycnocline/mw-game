//! 将在制、外接负载、待开工的申请依次合并。页内不共享写入，小批次在调用线程完成。
use super::{Page, PageExecutor, Plant, Schedule, ROWS};

impl Schedule {
    pub(super) fn visit(
        &mut self,
        pool: &impl PageExecutor,
        work: usize,
        threshold: usize,
        f: impl Fn(usize, &mut Page) + Send + Sync,
    ) {
        let run = |first, pages: &mut [Page]| {
            for (i, page) in pages.iter_mut().enumerate() {
                f((first + i) * ROWS, page);
            }
        };
        if work < threshold || self.pages.len() <= 1 {
            run(0, &mut self.pages);
        } else {
            pool.for_each(&mut self.pages, 1, run);
        }
    }

    pub(super) fn solve(
        &mut self,
        plant: &mut Plant,
        pool: &impl PageExecutor,
    ) -> Result<(), &'static str> {
        for client in &mut plant.clients {
            client.refuel(&mut plant.grid, plant.now);
        }
        self.wake(&plant.watches, false);
        let cells = &plant.parallel.cells;
        // 满槽的在制申请只会在完工或显式写入时变更。无外部用电器且供电
        // 条件也未变时复用授权和剩余期限，仍逐台提交本次进度与用能。
        if !self.pages.is_empty()
            && plant.clients.is_empty()
            && self.pages.iter().all(|p| p.sealed)
            && plant.unchanged_dispatch()
        {
            return Ok(());
        }
        let work = self
            .pages
            .iter()
            .filter(|p| !p.sealed)
            .map(Page::work)
            .sum();
        self.visit(pool, work, 1536, |base, page| page.collect(cells, base));
        self.loads.clear();
        for page in &mut self.pages {
            page.reuse &= page.running_offset == self.loads.len();
            page.running_offset = self.loads.len();
            self.loads.extend_from_slice(&page.running);
        }
        self.spans.clear();
        for client in &plant.clients {
            let start = self.loads.len();
            self.loads.extend(client.requests(plant.now));
            self.spans.push(start..self.loads.len());
        }
        for page in &mut self.pages {
            page.reuse &= page.starts.is_empty() || page.start_offset == self.loads.len();
            page.start_offset = self.loads.len();
            self.loads.extend_from_slice(&page.starts);
        }
        for (id, load) in self.loads.iter_mut().enumerate() {
            load.id = id;
        }
        let flows = plant.dispatch_scheduled(&self.loads, pool);
        let cells = &plant.parallel.cells;
        let loads = &self.loads;
        let same = std::sync::Arc::ptr_eq(&plant.flows, &flows);
        // 所有候选即使全部获批也不会溢出，且无跨页回调时，合并授权、扣料和期限计算。
        // 否则必须等全局校验和外设回调结束，才能提交任一页。
        let local = plant.clients.is_empty() && !self.pages.iter().any(|p| p.shared || p.check_seq);
        let grant = |p: &mut Page| {
            if same && p.reuse {
                p.commits = 0;
            } else {
                p.grants(loads, &flows);
                if local {
                    p.commit(cells);
                    p.limits(cells);
                }
            }
        };
        if loads.len() < 4096 {
            self.pages.iter_mut().for_each(grant);
        } else {
            pool.for_each(&mut self.pages, 1, |_, pages| {
                pages.iter_mut().for_each(grant)
            });
        }
        if local {
            plant.flows = flows;
            return Ok(());
        }
        if self.pages.iter().any(|p| p.overflow) {
            return Err("machine sequence exhausted");
        }
        for (client, span) in plant.clients.iter_mut().zip(&self.spans) {
            self.granted.clear();
            self.granted
                .extend(flows.loads[span.clone()].iter().map(|r| r.granted));
            client.step(plant.now, &self.granted);
        }
        let cells = &plant.parallel.cells;
        let commits = self.pages.iter().map(|p| p.commits).sum();
        if commits > 0 {
            // 外部来源回调可能观察其他设备，存在流体开工时保留全局顺序。
            if self.pages.iter().any(|page| page.shared) {
                for page in &mut self.pages {
                    page.commit(cells);
                }
            } else {
                self.visit(pool, commits, 256, |_, page| page.commit(cells));
            }
        }
        plant.flows = flows;
        Ok(())
    }
}
