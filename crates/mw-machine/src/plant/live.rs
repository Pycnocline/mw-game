//! 在线排产。每页只写自己的临时表，统一按设备编号和批次序号拼接。
//! 供电、管线和共享流体提交点仍由同一个事件时钟驱动。
mod page;
mod rank;
mod solve;
mod wake;
use std::sync::{Arc, Weak};
pub(crate) use wake::Notice;
pub(super) use wake::Watches;

/// 可跨帧复用的固定排产规则。决定只取决于设备状态与不可变配方表，变更规则须创建新实例。
pub type OrderSelector = dyn Fn(usize, &Machine) -> Option<(Recipe, u64)> + Send + Sync;
use super::{Machine, Plant};
use crate::{Factory, Recipe};
use mw_power::{LoadReq, PageExecutor};
use page::Page;
use std::ops::Range;

const ROWS: usize = 256;
type Policy<'a> = dyn Fn(usize, &Machine) -> Option<(Recipe, u64)> + Sync + 'a;

#[derive(Default)]
pub(super) struct Schedule {
    selector: Option<Weak<OrderSelector>>,
    pub(super) probe_ms: u64,
    sources: mw_power::SourceIndex,
    star: Option<Box<mw_power::StarDispatch>>,
    next_id: usize,
    rows: usize,
    pages: Vec<Page>,
    loads: Vec<LoadReq>,
    spans: Vec<Range<usize>>,
    granted: Vec<u64>,
    ranked: rank::Ranked,
    /// 上次分配按队伍重排过。
    in_turns: bool,
    /// 上次分配改动了队伍，下次不能沿用旧结果。
    turned: bool,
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
        self.plant.live.invalidate();
        self.tick_policy(target_ms, pool, &orders, &mut phase)
    }

    /// 跨帧保留休眠表。可变策略仍用 tick_scheduled，每次调用都重新检查所有设备。
    pub fn tick_indexed(
        &mut self,
        target_ms: u64,
        pool: &impl PageExecutor,
        orders: &Arc<OrderSelector>,
        mut phase: impl FnMut(&'static str),
    ) -> Result<(), &'static str> {
        let key = Arc::downgrade(orders);
        if !self
            .plant
            .live
            .selector
            .as_ref()
            .is_some_and(|last| last.ptr_eq(&key))
        {
            self.plant.live.invalidate();
        }
        let result = self.tick_policy(target_ms, pool, orders.as_ref(), &mut phase);
        if result.is_ok() {
            self.plant.live.selector = Some(key);
        }
        result
    }

    fn tick_policy(
        &mut self,
        target_ms: u64,
        pool: &impl PageExecutor,
        orders: &Policy<'_>,
        phase: &mut impl FnMut(&'static str),
    ) -> Result<(), &'static str> {
        if target_ms <= self.plant.now {
            return self.plant.live_events(target_ms, pool, orders, phase);
        }
        self.tick_segments(target_ms, |plant, next| {
            plant.live_events(next, pool, orders, phase)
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
        self.flush_ports();
        if self.parallel.cells.len() != self.machines.len() {
            self.parallel.cells = self.machines.values().cloned().collect();
        }
        // 连续窗口不记队伍，开了轮流开工就不进。
        if !self.fair_turns {
            let from = self.now;
            let done = self.advance_resident(target, pool, phase);
            // 中途退出也可能已经推进过一段。
            if done || self.now != from {
                self.ports.mark_stale();
            }
            if done {
                return Ok(());
            }
        }
        self.refresh_stale_ports();
        // 临时表不保留机器引用，拆除时所有旧端面立即失效。
        let mut s = std::mem::take(&mut self.live);
        let result = s.run(self, target, pool, orders, phase);
        if result.is_err() {
            s.invalidate();
            self.ports.mark_stale();
        }
        self.live = s;
        result
    }
}

impl Schedule {
    pub(super) fn invalidate(&mut self) {
        self.selector = None;
    }
    fn run(
        &mut self,
        plant: &mut Plant,
        target: u64,
        pool: &impl PageExecutor,
        orders: &Policy<'_>,
        phase: &mut impl FnMut(&'static str),
    ) -> Result<(), &'static str> {
        let n = plant.machines.len();
        let rebuild = self.next_id != plant.next_id || self.rows != n;
        if rebuild {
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
            page.begin(rebuild || self.selector.is_none());
        }
        self.wake(&plant.watches, rebuild || self.selector.is_none());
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
            if let Some(e) = self.sources.next_event_ms(&plant.grid, &plant.flows) {
                dt = dt.min(e);
            }
            for (_, client) in &plant.clients {
                if let Some(e) = client.next_event_ms(plant.now) {
                    dt = dt.min(e.saturating_sub(plant.now).max(1));
                }
            }
            let cells = &plant.parallel.cells;
            if self.pages.iter().any(|p| !p.timed) {
                let work = self.pages.iter().filter(|p| !p.timed).map(Page::work).sum();
                self.visit(pool, work, 1536, |_, page| {
                    if !page.timed {
                        page.limits(cells);
                    }
                });
            }
            let mut safe = u64::MAX;
            for page in &self.pages {
                dt = dt.min(page.next);
                safe = safe.min(page.safe);
            }
            phase("industry.event_limits");
            if dt > safe {
                return Err("machine energy counter exhausted");
            }
            self.sources.advance(&mut plant.grid, &plant.flows, dt);
            for (_, client) in &mut plant.clients {
                client.deliver(plant.now + dt);
            }
            plant.flush_ports();
            phase("industry.clients");
            let cells = &plant.parallel.cells;
            // 先搬运到区间末，才可提交本次完工。共用的输出槽按原设备顺序写。
            self.visit(pool, self.loads.len(), 1536, |_, page| {
                page.advance(cells, dt)
            });
            for page in &mut self.pages {
                page.finish(cells, dt);
            }
            self.refresh_moved(plant);
            self.turned |= self.pages.iter().any(|p| p.turned);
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
        for (_, client) in &mut plant.clients {
            client.deliver(plant.now);
        }
        plant.flush_ports();
        self.wake(&plant.watches, false);
        let cells = &plant.parallel.cells;
        let open = self.pages.iter().map(Page::open).sum();
        if open == 0 {
            return Ok(false);
        }
        self.visit(pool, open, 2048, |base, page| {
            page.orders(cells, base, policy, retry)
        });
        let mut again = false;
        for page in &mut self.pages {
            if page.has_proposal() {
                self.probe_ms = 0;
            }
            again |= page.apply_orders(cells, retry)?;
        }
        Ok(again)
    }
}

impl Plant {
    /// 连续窗口在当前线程处理的短表。较大的读取和回退工作仍可分派给模拟池。
    pub fn local_window(&self) -> bool {
        self.resident.as_ref().is_some_and(|r| r.small())
    }

    /// 下个区间可直接结算，宿主可免去外层线程池投递。实际推进仍会校验所有条件。
    pub fn can_defer_step(&self, ms: u64) -> bool {
        self.resident.as_ref().is_some_and(|r| r.short(self, ms))
    }
}
