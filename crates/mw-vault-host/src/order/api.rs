//! 界面用的订单接口：算计划、下单、看进度、撤单。

use std::collections::BTreeMap;

use super::fresh::Without;
use super::{book, machines, processor, Order, JOB, MAX_ORDERS};
use crate::VaultNet;
use mw_factory_host::FactoryState;
use mw_items::ItemRegistry;
use mw_vault::card::{CardBook, MachineId};
use mw_vault::dispatch::Dispatch;
use mw_vault::engine::{Engine, Stall};
use mw_vault::job::State;
use mw_vault::media::Medium;
use mw_vault::plan::{FirstMaker, Request};
use mw_vault::Key;
use mw_world::BlockAccess;
use mw_world::BlockPos;

pub use super::view::{OrderState, OrderView, PlanRow, PlanView};

impl VaultNet {
    /// 终端所在网络里能用的全部工艺卡。
    fn cards_of(
        &self,
        term: BlockPos,
        items: &ItemRegistry,
        factory: Option<&FactoryState>,
    ) -> CardBook {
        book(self, items, term, &|at| {
            machines::neighbor(factory, at).is_some()
        })
    }

    /// 终端所在网络里有工艺卡能做出来的物品，按编号。
    pub fn craftables(
        &self,
        term: BlockPos,
        items: &ItemRegistry,
        factory: Option<&FactoryState>,
    ) -> Vec<u32> {
        let book = self.cards_of(term, items, factory);
        let mut out: Vec<u32> = book
            .outputs()
            .filter(|r| r.0 == Medium::Item)
            .map(|r| r.1)
            .collect();
        out.sort_unstable();
        out
    }

    /// 算一份计划，不扣料。终端不在线时为 `None`。
    pub fn plan_order(
        &mut self,
        term: BlockPos,
        item: Key,
        qty: u64,
        items: &ItemRegistry,
        factory: Option<&FactoryState>,
    ) -> Option<PlanView> {
        let request = [Request {
            medium: Medium::Item,
            key: item,
            qty,
        }];
        let book = self.cards_of(term, items, factory);
        let engine = Engine::new(book);
        let mut stock = self.stock(term)?;
        let visible = Without {
            inner: &mut stock,
            hidden: Some((Medium::Item, item)),
        };
        let plan = engine.preview(&visible, &request, &FirstMaker);
        let mut rows: BTreeMap<Key, PlanRow> = BTreeMap::new();
        let mut row = |k: Key| {
            let blank = PlanRow {
                item: k,
                used: 0,
                missing: 0,
                made: 0,
            };
            rows.entry(k).or_insert(blank);
        };
        let mut made: BTreeMap<Key, u64> = BTreeMap::new();
        for step in &plan.steps {
            for o in engine
                .book
                .get(step.card)
                .into_iter()
                .flat_map(|c| &c.outputs)
            {
                *made.entry(o.key).or_default() += o.qty.saturating_mul(step.batches);
            }
        }
        for &(_, k) in plan.used.keys().chain(plan.missing.keys()) {
            row(k);
        }
        made.keys().for_each(|&k| row(k));
        for (k, r) in &mut rows {
            r.used = plan.used.get(&(Medium::Item, *k)).copied().unwrap_or(0);
            r.missing = plan.missing.get(&(Medium::Item, *k)).copied().unwrap_or(0);
            r.made = made.get(k).copied().unwrap_or(0);
        }
        let mut rows: Vec<PlanRow> = rows.into_values().collect();
        rows.sort_by_key(|r| (r.missing == 0, r.made == 0, r.item));
        Some(PlanView {
            ready: plan.confirmable(),
            rows,
        })
    }

    /// 确认下单：重新核对后扣料开工。缺料、订单太多或终端断网时返回 `false`。
    ///
    /// 要做的成品不从库存里凑，全部现做：下单 `qty` 个就是在库存之外再多 `qty` 个。
    pub fn start_order(
        &mut self,
        term: BlockPos,
        item: Key,
        qty: u64,
        items: &ItemRegistry,
        factory: Option<&FactoryState>,
    ) -> bool {
        let request = [Request {
            medium: Medium::Item,
            key: item,
            qty,
        }];
        let book = self.cards_of(term, items, factory);
        if self.orders.list.len() >= MAX_ORDERS {
            return false;
        }
        let mut engine = Engine::new(book);
        engine.wait_for_machines();
        let Some(mut stock) = self.stock(term) else {
            return false;
        };
        let mut visible = Without {
            inner: &mut stock,
            hidden: Some((Medium::Item, item)),
        };
        if engine
            .submit(1, &mut visible, &request, &FirstMaker, processor())
            .is_err()
        {
            return false;
        }
        let total = engine.job(JOB).map_or(0, |j| {
            j.pending.iter().map(|p| p.left).sum::<u64>() + j.flights.len() as u64
        });
        let id = self.orders.next_id;
        self.orders.next_id += 1;
        self.orders.list.push(Order {
            id,
            term,
            key: item,
            qty,
            total,
            dropped: 0,
            engine,
            dispatch: Dispatch::default(),
        });
        true
    }

    /// 全部订单，新的在前。断网的订单改走正在查看的终端 `term`。
    pub fn orders_view(
        &mut self,
        term: BlockPos,
        items: &ItemRegistry,
        world: &dyn BlockAccess,
        factory: Option<&mut FactoryState>,
    ) -> Vec<OrderView> {
        let adopt = self.site().online(term);
        let mut orders = std::mem::take(&mut self.orders);
        for o in &mut orders.list {
            if adopt && !self.site().online(o.term) {
                o.term = term;
            }
        }
        let ends =
            machines::Machines::new(factory, world, &self.providers, items, Default::default());
        let mut out: Vec<OrderView> = orders
            .list
            .iter()
            .rev()
            .map(|o| {
                let job = o.engine.job(JOB);
                let left = job.map_or(0, |j| {
                    j.pending.iter().map(|p| p.left).sum::<u64>() + j.flights.len() as u64
                });
                let state = job.map_or(State::Done, |j| j.state);
                let flying = job.is_some_and(|j| !j.flights.is_empty());
                let trouble = o.dispatch.trouble(&o.engine, &ends, JOB);
                let state = match state {
                    _ if !self.site().online(o.term) => OrderState::Offline,
                    _ if !o.engine.overflow.is_empty() => OrderState::StorageFull,
                    State::Cancelled if flying => OrderState::Cancelling,
                    State::Cancelled => OrderState::Cancelled,
                    State::Done => OrderState::Done,
                    State::Running if !self.compute.granted(o.id) => OrderState::Queued,
                    State::Running => running_state(&o.engine, trouble),
                };
                let done = match state {
                    OrderState::Done => o.total,
                    _ => o.total.saturating_sub(left + o.dropped),
                };
                OrderView {
                    id: o.id,
                    item: o.key,
                    qty: o.qty,
                    done,
                    total: o.total,
                    state,
                }
            })
            .collect();
        self.orders = orders;
        out.splice(0..0, self.keep_views(term));
        out
    }

    /// 撤单。进行中的订单停止开新批次；已经撤过的放弃等待机器里的料；结束的从列表里清掉。
    /// `id` 是常备规则号时停掉规则；是规则挂着的自动订单时连规则一起停。
    pub fn cancel_order(&mut self, term: BlockPos, id: u64) {
        if self.stop_keep(id) {
            return;
        }
        let mut orders = std::mem::take(&mut self.orders);
        if let Some(i) = orders.list.iter().position(|o| o.id == id) {
            let o = &mut orders.list[i];
            if !self.site().online(o.term) {
                o.term = term;
            }
            let ended = o
                .engine
                .job(JOB)
                .is_none_or(|j| j.state != State::Running && j.flights.is_empty());
            if ended && o.engine.overflow.is_empty() {
                orders.list.remove(i);
            } else if let Some(mut stock) = self.stock(o.term) {
                // 撤单清掉没开的批次，放弃清掉机器里的批次：两者都不算做完。
                let counts = |e: &Engine| {
                    e.job(JOB).map_or((0, 0), |j| {
                        let pending = j.pending.iter().map(|p| p.left).sum::<u64>();
                        (pending, j.flights.len() as u64)
                    })
                };
                let (pending, flying) = counts(&o.engine);
                if o.engine.cancel(JOB, &mut stock) {
                    o.dropped += pending;
                } else {
                    o.dispatch.abandon(&mut o.engine, JOB, &mut stock);
                    o.dropped += flying.saturating_sub(counts(&o.engine).1);
                }
            }
        }
        self.orders = orders;
    }
}

fn running_state(engine: &Engine, trouble: Option<(MachineId, Stall)>) -> OrderState {
    use mw_vault::engine::Wait;
    match trouble {
        Some((_, Stall::NoPower)) => OrderState::NoPower,
        Some((_, Stall::OutputFull)) => OrderState::OutputFull,
        Some((_, Stall::Isolated)) => OrderState::NoMachine,
        Some((_, Stall::Busy)) => OrderState::MachineBusy,
        None if engine.wait_of(JOB) != Wait::Nothing => OrderState::Overdue,
        None => OrderState::Running,
    }
}
