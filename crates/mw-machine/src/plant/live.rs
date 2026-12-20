//! 在线排产。每页只写自己的临时表，统一按设备编号和批次序号拼接。
//! 供电、管线和共享流体提交点仍由同一个事件时钟驱动。
mod page;
use super::{Machine, Plant};
use crate::{Factory, Recipe};
use mw_power::{LoadReq, PageExecutor};
use page::Page;
use std::ops::Range;

const ROWS: usize = 256;
type Policy<'a> = dyn Fn(usize, &Machine) -> Option<(Recipe, u64)> + Sync + 'a;

#[derive(Default)]
pub(super) struct Schedule {
    next_id: usize,
    rows: usize,
    pages: Vec<Page>,
    loads: Vec<LoadReq>,
    spans: Vec<Range<usize>>,
    granted: Vec<u64>,
}

impl Factory {
    /// 按有序请求表执行自动排产。策略只读本机，不能依赖调用顺序或修改共享状态。
    /// 同一次推进内相同设备状态必须得出相同决定。阶段通知只供宿主计时，
    /// 不得修改设备。推进期间共享端口只允许由本工厂的事件回调写入，
    /// 外部用电器可以搬运物品和流体，不得修改在制批次、槽数和订单。
    pub fn tick_scheduled(
        &mut self,
        target_ms: u64,
        pool: &impl PageExecutor,
        orders: impl Fn(usize, &Machine) -> Option<(Recipe, u64)> + Sync,
        mut phase: impl FnMut(&'static str),
    ) -> Result<(), &'static str> {
        if target_ms <= self.plant.now {
            return self.plant.live_events(target_ms, pool, &orders, &mut phase);
        }
        self.tick_segments(target_ms, |plant, next| {
            plant.live_events(next, pool, &orders, &mut phase)
        })
    }
}

impl Plant {
    fn live_events(
        &mut self,
        target: u64,
        pool: &impl PageExecutor,
        orders: &Policy<'_>,
        phase: &mut impl FnMut(&'static str),
    ) -> Result<(), &'static str> {
        if target < self.now {
            return Err("cannot move game time backwards");
        }
        self.parallel.invalidate();
        if self.parallel.cells.len() != self.machines.len() {
            self.parallel.cells = self.machines.values().cloned().collect();
        }
        // 临时表不保留机器引用，拆除时所有旧端面立即失效。
        let mut s = std::mem::take(&mut self.live);
        let result = s.run(self, target, pool, orders, phase);
        self.live = s;
        result
    }
}

impl Schedule {
    fn run(
        &mut self,
        plant: &mut Plant,
        target: u64,
        pool: &impl PageExecutor,
        orders: &Policy<'_>,
        phase: &mut impl FnMut(&'static str),
    ) -> Result<(), &'static str> {
        let n = plant.machines.len();
        if self.next_id != plant.next_id || self.rows != n {
            self.pages.resize_with(n.div_ceil(ROWS), Page::default);
            for page in &mut self.pages {
                page.ids.clear();
            }
            for (row, &id) in plant.machines.keys().enumerate() {
                self.pages[row / ROWS].ids.push(id);
            }
            self.next_id = plant.next_id;
            self.rows = n;
        }
        for page in &mut self.pages {
            page.begin();
        }
        loop {
            self.order(plant, pool, orders, false)?;
            phase("industry.orders");
            loop {
                self.solve(plant, pool)?;
                phase("industry.solve");
                let again = self.order(plant, pool, orders, true)?;
                phase("industry.orders");
                if !again {
                    break;
                }
            }
            if plant.now == target {
                return Ok(());
            }
            let mut dt = target - plant.now;
            if let Some(e) = plant.grid.next_event_ms(&plant.flows) {
                dt = dt.min(e);
            }
            for client in &plant.clients {
                if let Some(e) = client.next_event_ms(plant.now) {
                    dt = dt.min(e.saturating_sub(plant.now).max(1));
                }
            }
            let cells = &plant.parallel.cells;
            pool.for_each(&mut self.pages, 1, |_, pages| {
                for page in pages {
                    page.limits(cells);
                }
            });
            let mut safe = u64::MAX;
            for page in &self.pages {
                dt = dt.min(page.next);
                safe = safe.min(page.safe);
            }
            phase("industry.event_limits");
            if dt > safe {
                return Err("machine energy counter exhausted");
            }
            plant.grid.advance(&plant.flows, dt);
            for client in &mut plant.clients {
                client.deliver(plant.now + dt);
            }
            // 先搬运到区间末，才可提交本次完工。共用的输出槽按原设备顺序写。
            pool.for_each(&mut self.pages, 1, |_, pages| {
                for page in pages {
                    page.advance(cells, dt);
                }
            });
            for page in &mut self.pages {
                page.finish(cells, dt);
            }
            plant.now += dt;
            phase("industry.advance");
        }
    }

    fn order(
        &mut self,
        plant: &mut Plant,
        pool: &impl PageExecutor,
        policy: &Policy<'_>,
        retry: bool,
    ) -> Result<bool, &'static str> {
        if retry && plant.clients.is_empty() && !self.pages.iter().any(|p| p.started) {
            return Ok(false);
        }
        for client in &mut plant.clients {
            client.deliver(plant.now);
        }
        let cells = &plant.parallel.cells;
        pool.for_each(&mut self.pages, 1, |first, pages| {
            for (i, page) in pages.iter_mut().enumerate() {
                page.orders(cells, (first + i) * ROWS, policy, retry);
            }
        });
        let mut again = false;
        for page in &mut self.pages {
            again |= page.apply_orders(cells, retry)?;
        }
        Ok(again)
    }

    fn solve(&mut self, plant: &mut Plant, pool: &impl PageExecutor) -> Result<(), &'static str> {
        for client in &mut plant.clients {
            client.refuel(&mut plant.grid, plant.now);
        }
        let cells = &plant.parallel.cells;
        pool.for_each(&mut self.pages, 1, |first, pages| {
            for (i, page) in pages.iter_mut().enumerate() {
                page.collect(cells, (first + i) * ROWS);
            }
        });
        self.loads.clear();
        for page in &mut self.pages {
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
            page.start_offset = self.loads.len();
            self.loads.extend_from_slice(&page.starts);
        }
        for (id, load) in self.loads.iter_mut().enumerate() {
            load.id = id;
        }
        let flows = plant.dispatch(&self.loads);
        pool.for_each(&mut self.pages, 1, |_, pages| {
            for page in pages {
                page.grants(&self.loads, &flows);
            }
        });
        if self.pages.iter().any(|p| p.overflow) {
            return Err("machine sequence exhausted");
        }
        for (client, span) in plant.clients.iter_mut().zip(&self.spans) {
            self.granted.clear();
            self.granted
                .extend(flows.loads[span.clone()].iter().map(|r| r.granted));
            client.step(plant.now, &self.granted);
        }
        for page in &self.pages {
            page.commit(&plant.parallel.cells);
        }
        plant.flows = flows;
        Ok(())
    }
}
