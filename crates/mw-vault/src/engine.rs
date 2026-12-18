//! 制作引擎：确认订单、按游戏时间推进、回流去重、撤单。
//!
//! 结果只依赖调用方给的时刻，不依赖更新频率：`advance` 逐个处理到期事件，
//! 每个事件时刻先结算到期批次，再按任务编号发新批次。

use std::collections::{BTreeMap, BTreeSet};

use crate::card::{CardBook, MachineId};
use crate::job::{Job, JobId, Receipt, State};
use crate::media::Medium;
use crate::plan::{expand, Chooser, Plan, Request};
use crate::processor::{Processor, Shortage};
use crate::vault::Vault;

/// 机器没按时回流时的等待原因，来自机器自己的状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stall {
    NoPower,
    OutputFull,
    Isolated,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubmitError {
    /// 预览有缺口或循环。
    NotConfirmable,
    Capacity(Shortage),
    /// 确认时库存已经变少。
    StockChanged,
}

/// 任务当前在等什么。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wait {
    Nothing,
    /// 回流超过卡上时长的 3 倍，附机器的等待原因。任务继续等待，不自动重发。
    Timeout {
        machine: MachineId,
        reason: Option<Stall>,
    },
}

#[derive(Default)]
pub struct Engine {
    pub book: CardBook,
    jobs: BTreeMap<JobId, Job>,
    ops: BTreeMap<u64, JobId>,
    receipts: BTreeSet<Receipt>,
    stalls: BTreeMap<MachineId, Stall>,
    /// 放不进网络的回流产物，留在这里，不销毁。
    pub overflow: BTreeMap<(Medium, u32), u64>,
    next_job: JobId,
    now: u64,
}

impl Engine {
    pub fn new(book: CardBook) -> Self {
        Self {
            book,
            ..Self::default()
        }
    }

    pub fn job(&self, id: JobId) -> Option<&Job> {
        self.jobs.get(&id)
    }

    pub fn stall(&mut self, machine: MachineId, why: Stall) {
        self.stalls.insert(machine, why);
    }

    pub fn unstall(&mut self, machine: MachineId) {
        self.stalls.remove(&machine);
    }

    /// 预览：只读，不扣料、不占位。
    pub fn preview(&self, vault: &Vault, requests: &[Request], chooser: &dyn Chooser) -> Plan {
        let mut stock = BTreeMap::new();
        for m in [Medium::Item, Medium::Fluid] {
            for (k, n) in vault.listing(m) {
                stock.insert((m, k), n);
            }
        }
        expand(&self.book, &stock, requests, chooser)
    }

    /// 确认：重新核对库存和处理器，全部满足才扣料建任务。同一操作编号重试只返回原结果。
    pub fn submit(
        &mut self,
        op: u64,
        vault: &mut Vault,
        requests: &[Request],
        chooser: &dyn Chooser,
        processor: Processor,
    ) -> Result<JobId, SubmitError> {
        if let Some(&id) = self.ops.get(&op) {
            return Ok(id);
        }
        let plan = self.preview(vault, requests, chooser);
        if !plan.confirmable() {
            return Err(SubmitError::NotConfirmable);
        }
        processor
            .check(plan.volume, plan.fluid_volume)
            .map_err(SubmitError::Capacity)?;
        if plan.used.iter().any(|(&(m, k), &n)| vault.total(m, k) < n) {
            return Err(SubmitError::StockChanged);
        }
        for (&(m, k), &n) in &plan.used {
            vault.extract(m, k, n);
        }
        let id = self.next_job;
        self.next_job += 1;
        self.jobs.insert(id, Job::new(id, &plan, processor));
        self.ops.insert(op, id);
        self.issue_all(self.now);
        Ok(id)
    }

    fn issue_all(&mut self, now: u64) {
        let mut busy: BTreeSet<MachineId> = self
            .jobs
            .values()
            .flat_map(|j| j.flights.iter().filter_map(|f| f.machine))
            .collect();
        for job in self.jobs.values_mut() {
            job.issue(now, &self.book, &mut busy);
        }
    }

    /// 推进到 `now`。每个到期时刻先结算回流，再发新批次，最后检查完成。
    pub fn advance(&mut self, now: u64, vault: &mut Vault) {
        loop {
            let due = self
                .jobs
                .values()
                .flat_map(|j| {
                    j.flights
                        .iter()
                        .filter(|f| !self.stalls.contains_key(&f.machine.unwrap_or(u32::MAX)))
                        .map(|f| f.due)
                })
                .filter(|&d| d <= now)
                .min();
            let Some(t) = due else { break };
            self.now = t;
            self.settle(t, vault);
            self.issue_all(t);
            self.finish(vault);
        }
        self.now = now;
    }

    fn settle(&mut self, t: u64, vault: &mut Vault) {
        let ids: Vec<JobId> = self.jobs.keys().copied().collect();
        for id in ids {
            let done: Vec<_> = self.jobs[&id]
                .flights
                .iter()
                .filter(|f| f.due <= t && !self.stalls.contains_key(&f.machine.unwrap_or(u32::MAX)))
                .copied()
                .collect();
            for f in done {
                let outs = self
                    .book
                    .get(f.card)
                    .map(|c| c.outputs.clone())
                    .unwrap_or_default();
                self.jobs
                    .get_mut(&id)
                    .unwrap()
                    .flights
                    .retain(|x| x.batch != f.batch);
                for (i, o) in outs.iter().enumerate() {
                    self.receive(
                        Receipt {
                            job: id,
                            batch: f.batch,
                            output: i as u32,
                        },
                        o.medium,
                        o.key,
                        o.qty,
                        vault,
                    );
                }
            }
        }
    }

    /// 收一个回流。凭据已处理过就忽略，不重复增加实存。
    /// 任务还在跑时进任务暂存，撤单或已结束的任务产物进公共存储。
    pub fn receive(
        &mut self,
        r: Receipt,
        medium: Medium,
        key: u32,
        qty: u64,
        vault: &mut Vault,
    ) -> bool {
        if !self.receipts.insert(r) {
            return false;
        }
        match self.jobs.get_mut(&r.job) {
            Some(j) if j.state == State::Running => {
                *j.pool.entry((medium, key)).or_insert(0) += qty
            }
            _ => self.hand_to_vault(medium, key, qty, vault),
        }
        true
    }

    fn hand_to_vault(&mut self, medium: Medium, key: u32, qty: u64, vault: &mut Vault) {
        let dep = vault.insert(medium, key, qty);
        if dep.rest > 0 {
            *self.overflow.entry((medium, key)).or_insert(0) += dep.rest;
        }
    }

    fn finish(&mut self, vault: &mut Vault) {
        let ids: Vec<JobId> = self
            .jobs
            .iter()
            .filter(|(_, j)| j.state == State::Running && j.finished())
            .map(|(&i, _)| i)
            .collect();
        for id in ids {
            let pool = std::mem::take(&mut self.jobs.get_mut(&id).unwrap().pool);
            self.jobs.get_mut(&id).unwrap().state = State::Done;
            for ((m, k), n) in pool {
                self.hand_to_vault(m, k, n, vault);
            }
        }
    }

    /// 撤单：未发出的步骤释放预留，已推进机器的批次继续加工，产物进公共存储，
    /// 不计入该任务。重复撤单不重复退料。
    pub fn cancel(&mut self, id: JobId, vault: &mut Vault) -> bool {
        let Some(job) = self.jobs.get_mut(&id).filter(|j| j.state == State::Running) else {
            return false;
        };
        job.state = State::Cancelled;
        job.pending.clear();
        let pool = std::mem::take(&mut job.pool);
        for ((m, k), n) in pool {
            self.hand_to_vault(m, k, n, vault);
        }
        true
    }

    /// 任务在等什么。
    pub fn wait_of(&self, id: JobId) -> Wait {
        let Some(job) = self.jobs.get(&id) else {
            return Wait::Nothing;
        };
        for f in &job.flights {
            let declared = self.book.get(f.card).map_or(0, |c| c.duration_ms);
            if let Some(m) = f.machine {
                if self.now > f.start + 3 * declared
                    && (self.stalls.contains_key(&m) || self.now >= f.due)
                {
                    return Wait::Timeout {
                        machine: m,
                        reason: self.stalls.get(&m).copied(),
                    };
                }
            }
        }
        Wait::Nothing
    }
}
