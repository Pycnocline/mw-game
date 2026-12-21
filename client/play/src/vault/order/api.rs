//! 界面用的订单接口：算计划、下单、看进度、撤单。

use std::collections::BTreeMap;

use super::{book, machines, processor, Order, JOB, MAX_ORDERS};
use crate::game::VoxelGame;
use crate::vault::VaultNet;
use mw_vault::card::{CardBook, MachineId};
use mw_vault::dispatch::Dispatch;
use mw_vault::engine::{Engine, Stall};
use mw_vault::job::State;
use mw_vault::media::Medium;
use mw_vault::plan::{FirstMaker, Request};
use mw_vault::Key;
use mw_world::BlockPos;

/// 计划里一种物品的账。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlanRow {
    pub item: u32,
    /// 直接用库存的数量。
    pub used: u64,
    /// 缺的数量，没有库存也做不出来。
    pub missing: u64,
    /// 要现做的数量。
    pub made: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanView {
    /// 缺料的排在前面。
    pub rows: Vec<PlanRow>,
    /// 能否开工。
    pub ready: bool,
}

/// 订单此刻的状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrderState {
    Running,
    /// 供料口旁的机器没有接手或没出货。
    NoPower,
    OutputFull,
    NoMachine,
    MachineBusy,
    Overdue,
    /// 下单的终端断网了，进度暂停。
    Offline,
    /// 产物或退料放不进网络。
    StorageFull,
    /// 已撤单，等机器里的料做完。
    Cancelling,
    Cancelled,
    Done,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrderView {
    pub id: u64,
    pub item: u32,
    pub qty: u64,
    pub done: u64,
    pub total: u64,
    pub state: OrderState,
}

impl VoxelGame {
    /// 用终端所在网络里的工艺卡做一件事。库网未启用时为 `None`。
    fn with_cards<T>(
        &mut self,
        term: BlockPos,
        f: impl FnOnce(CardBook, &mut VaultNet) -> T,
    ) -> Option<T> {
        let p = self.dim.simulation.edit(mw_mod_vault::VAULT_ID)?;
        let net = p.vault.as_mut()?;
        let factory = p.factory.as_ref();
        let cards = book(net, &p.base.items, term, &|at| {
            machines::neighbor(factory, at).is_some()
        });
        Some(f(cards, net))
    }

    /// 终端所在网络里有工艺卡能做出来的物品，按编号。
    pub fn order_craftables(&mut self, term: BlockPos) -> Vec<u32> {
        self.with_cards(term, |book, _| {
            let mut out: Vec<u32> = book
                .outputs()
                .filter(|r| r.0 == Medium::Item)
                .map(|r| r.1)
                .collect();
            out.sort_unstable();
            out
        })
        .unwrap_or_default()
    }

    /// 算一份计划，不扣料。终端不在线时为 `None`。
    pub fn order_plan(&mut self, term: BlockPos, item: Key, qty: u64) -> Option<PlanView> {
        let request = [Request {
            medium: Medium::Item,
            key: item,
            qty,
        }];
        self.with_cards(term, |book, net| {
            let engine = Engine::new(book);
            let stock = net.stock(term)?;
            let plan = engine.preview(&stock, &request, &FirstMaker);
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
        })?
    }

    /// 确认下单：重新核对后扣料开工。缺料、订单太多或终端断网时返回 `false`。
    pub fn order_start(&mut self, term: BlockPos, item: Key, qty: u64) -> bool {
        let request = [Request {
            medium: Medium::Item,
            key: item,
            qty,
        }];
        self.with_cards(term, |book, net| {
            if net.orders.list.len() >= MAX_ORDERS {
                return false;
            }
            let mut engine = Engine::new(book);
            engine.wait_for_machines();
            let Some(mut stock) = net.stock(term) else {
                return false;
            };
            if engine
                .submit(1, &mut stock, &request, &FirstMaker, processor())
                .is_err()
            {
                return false;
            }
            let total = engine.job(JOB).map_or(0, |j| {
                j.pending.iter().map(|p| p.left).sum::<u64>() + j.flights.len() as u64
            });
            let id = net.orders.next_id;
            net.orders.next_id += 1;
            net.orders.list.push(Order {
                id,
                term,
                key: item,
                qty,
                total,
                engine,
                dispatch: Dispatch::default(),
            });
            true
        })
        .unwrap_or(false)
    }

    /// 全部订单，新的在前。断网的订单改走正在查看的终端 `term`。
    pub fn order_list(&mut self, term: BlockPos) -> Vec<OrderView> {
        let Some(p) = self.dim.simulation.edit(mw_mod_vault::VAULT_ID) else {
            return Vec::new();
        };
        let Some(net) = p.vault.as_mut() else {
            return Vec::new();
        };
        let adopt = net.site().online(term);
        let mut orders = std::mem::take(&mut net.orders);
        for o in &mut orders.list {
            if adopt && !net.site().online(o.term) {
                o.term = term;
            }
        }
        let world = self.dim.streamer.world();
        let items = &p.base.items;
        let factory = p.factory.as_mut();
        let ends =
            machines::Machines::new(factory, world, &net.providers, items, Default::default());
        let out = orders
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
                    _ if !net.site().online(o.term) => OrderState::Offline,
                    _ if !o.engine.overflow.is_empty() => OrderState::StorageFull,
                    State::Cancelled if flying => OrderState::Cancelling,
                    State::Cancelled => OrderState::Cancelled,
                    State::Done => OrderState::Done,
                    State::Running => running_state(&o.engine, trouble),
                };
                let done = match state {
                    OrderState::Done => o.total,
                    _ => o.total.saturating_sub(left),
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
        net.orders = orders;
        out
    }

    /// 撤单。进行中的订单停止开新批次；已经撤过的放弃等待机器里的料；结束的从列表里清掉。
    pub fn order_cancel(&mut self, term: BlockPos, id: u64) {
        let Some(p) = self.dim.simulation.edit(mw_mod_vault::VAULT_ID) else {
            return;
        };
        let Some(net) = p.vault.as_mut() else {
            return;
        };
        let mut orders = std::mem::take(&mut net.orders);
        if let Some(i) = orders.list.iter().position(|o| o.id == id) {
            let o = &mut orders.list[i];
            if !net.site().online(o.term) {
                o.term = term;
            }
            let ended = o
                .engine
                .job(JOB)
                .is_none_or(|j| j.state != State::Running && j.flights.is_empty());
            if ended && o.engine.overflow.is_empty() {
                orders.list.remove(i);
            } else if let Some(mut stock) = net.stock(o.term) {
                if !o.engine.cancel(JOB, &mut stock) {
                    o.dispatch.abandon(&mut o.engine, JOB, &mut stock);
                }
            }
        }
        net.orders = orders;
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
