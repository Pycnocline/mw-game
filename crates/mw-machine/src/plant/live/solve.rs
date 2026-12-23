//! 将在制、外接负载、待开工的申请依次合并。页内不共享写入，小批次在调用线程完成。
use super::page::Granted;
use super::{LoadReq, Page, PageExecutor, Plant, Schedule, ROWS};
use mw_power::{Allocation, PowerClient};

#[cfg(test)]
mod tests;

// 从左向右连续覆盖，不会触碰后面仍处于原位置的页。
fn replace(loads: &mut Vec<LoadReq>, start: usize, requests: &[LoadReq]) {
    for (i, &req) in requests.iter().enumerate() {
        let id = start + i;
        let load = LoadReq { id, ..req };
        if let Some(old) = loads.get_mut(id) {
            *old = load;
        } else {
            loads.push(load);
        }
    }
}

impl Schedule {
    // 在制、外接、开工三段共用一张表。页内容和起点都没变时保留原行及编号。
    // 外设请求必须每轮查询，长度变化时重新定位后面的开工申请。
    fn refresh_loads(&mut self, plant: &Plant) -> bool {
        let mut next = 0;
        let mut unchanged = !self.pages.is_empty();
        for page in &mut self.pages {
            page.reuse &= page.running_offset == next;
            page.running_offset = next;
            if !page.reuse {
                replace(&mut self.loads, next, &page.running);
            }
            next += page.running.len();
        }
        self.spans.clear();
        for (_, client) in &plant.clients {
            let start = next;
            let mut requests = client.requests(plant.now);
            for req in &mut requests {
                req.id = next;
                next += 1;
            }
            if self.loads.get(start..next) != Some(requests.as_slice()) {
                replace(&mut self.loads, start, &requests);
                unchanged = false;
            }
            self.spans.push(start..next);
        }
        for page in &mut self.pages {
            page.reuse &= page.starts.is_empty() || page.start_offset == next;
            page.start_offset = next;
            if !page.reuse {
                replace(&mut self.loads, next, &page.starts);
                unchanged = false;
            }
            next += page.starts.len();
        }
        unchanged &= next == self.loads.len();
        self.loads.truncate(next);
        unchanged
    }

    fn current(&self, plant: &Plant) -> bool {
        plant.unchanged_dispatch()
            || self
                .star
                .as_ref()
                .is_some_and(|s| s.current(&plant.grid, &plant.flows))
    }

    // 外设放在最后一个在制页，之后才轮到各页开工。分配结果可以原位更新，
    // 须先排除仍可能因序号溢出而取消的提交。授权位即使地址未变也要重新计算。
    fn incremental(&mut self, plant: &mut Plant, pool: &impl PageExecutor) -> bool {
        let spec = plant.grid.spec();
        if self.loads.len() < 1024
            || spec.sources.len() != 1
            || spec.links.is_empty()
            || !spec.stores.is_empty()
            || spec.links.len() + 1 != spec.nodes
            || !plant.allocator.supports_flow_windows()
            || !plant.allocator.supports_scheduled_flow()
            || self.pages.iter().any(|p| p.check_seq)
        {
            self.star = None;
            return false;
        }
        let span = match (self.spans.first(), self.spans.last()) {
            (Some(a), Some(b)) => a.start..b.end,
            _ => 0..0,
        };
        let external = &self.loads[span];
        let pages = &self.pages;
        self.star
            .get_or_insert_with(Box::default)
            .update(
                &plant.grid,
                pages.len() + 1,
                |i| {
                    if i == pages.len() {
                        (external, &[], true)
                    } else {
                        let p = &pages[i];
                        (&p.running, &p.starts, !p.reuse)
                    }
                },
                &mut plant.flows,
                pool,
            )
            .is_some()
    }

    fn step_clients(
        &mut self,
        clients: &mut [(usize, Box<dyn PowerClient>)],
        now: u64,
        flows: &Allocation,
    ) {
        for ((_, client), span) in clients.iter_mut().zip(&self.spans) {
            self.granted.clear();
            self.granted
                .extend(flows.loads[span.clone()].iter().map(|r| r.granted));
            client.step(now, &self.granted);
        }
    }

    /// 只更新库存变过的机器的端口副本。整厂逐台复制会比推进本身还慢。
    pub(super) fn refresh_moved(&mut self, plant: &mut Plant) {
        let cells = std::mem::take(&mut plant.parallel.cells);
        for (base, page) in self.pages.iter_mut().enumerate() {
            let moved = page.take_moved().iter();
            plant.refresh_cells(moved.map(|i| (page.ids[i], &cells[base * ROWS + i])));
        }
        plant.parallel.cells = cells;
        plant.refresh_raw_ports();
    }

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
        for (_, client) in &mut plant.clients {
            client.refuel(&mut plant.grid, plant.now);
        }
        self.wake(&plant.watches, false);
        let cells = &plant.parallel.cells;
        // 满槽的在制申请只会在完工或显式写入时变更。无外部用电器且供电
        // 条件也未变时复用授权和剩余期限，仍逐台提交本次进度与用能。
        if !self.pages.is_empty()
            && plant.clients.is_empty()
            && !self.turned
            && self.pages.iter().all(|p| p.sealed)
            && self.current(plant)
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
        if self.refresh_loads(plant) && !self.turned && self.current(plant) {
            self.step_clients(&mut plant.clients, plant.now, &plant.flows);
            plant.flush_ports();
            return Ok(());
        }
        let fair = plant.fair_turns;
        let was_ranked = self.in_turns;
        self.in_turns = fair && self.rank();
        if self.in_turns {
            self.star = None;
        }
        let incremental = !self.in_turns && self.incremental(plant, pool);
        let loads = if self.in_turns {
            &self.ranked.loads
        } else {
            &self.loads
        };
        let flows = if incremental {
            plant.flows.clone()
        } else {
            plant.dispatch_scheduled(loads, pool)
        };
        let cells = &plant.parallel.cells;
        // 排队次序变了时，同样的流量也会落到不同机器上，不能沿用上一轮的授权。
        let same = !incremental
            && was_ranked == self.in_turns
            && (!self.in_turns || self.ranked.same_order)
            && std::sync::Arc::ptr_eq(&plant.flows, &flows);
        let granted = Granted {
            loads,
            flows: &flows,
            order: self.in_turns.then_some(self.ranked.order.as_slice()),
            fair,
        };
        // 所有候选即使全部获批也不会溢出，且无跨页回调时，合并授权、扣料和期限计算。
        // 否则必须等全局校验和外设回调结束，才能提交任一页。
        let local = plant.clients.is_empty() && !self.pages.iter().any(|p| p.shared || p.check_seq);
        let grant = |p: &mut Page| {
            if same && p.reuse {
                p.commits = 0;
                p.turned = false;
            } else {
                p.grants(&granted);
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
        self.turned = self.pages.iter().any(|p| p.turned);
        if local {
            self.refresh_moved(plant);
            plant.flows = flows;
            return Ok(());
        }
        if self.pages.iter().any(|p| p.overflow) {
            return Err("machine sequence exhausted");
        }
        self.step_clients(&mut plant.clients, plant.now, &flows);
        plant.flush_ports();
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
        self.refresh_moved(plant);
        plant.flows = flows;
        Ok(())
    }
}
