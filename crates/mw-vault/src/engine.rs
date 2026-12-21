//! 制作引擎：确认订单、按游戏时间推进、回流去重、撤单。
//!
//! 结果只依赖调用方给的时刻，不依赖更新频率：`advance` 逐个处理到期事件，
//! 每个事件时刻先结算到期批次，再按任务编号发新批次。
//! 到期时刻和等机器的任务由 `schedule` 登记，一次事件只处理受它影响的任务。
//!
//! 已结束的任务只留最近 [`ENDED_KEPT`] 个，连同各自的操作编号。更早的任务查不到，
//! 重发它的操作编号会被当成新订单。进行中的任务不受限制。

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::card::{CardBook, MachineId};
use crate::job::{Job, JobId, Receipt, State};
use crate::media::Medium;
use crate::plan::{expand, Chooser, Claims, Expansion, Plan, Request};
use crate::processor::{Processor, Shortage};
use crate::vault::Stock;

mod external;
#[cfg(test)]
mod oracle;
mod returns;
mod save;
mod schedule;
#[cfg(test)]
mod tests;
use schedule::Schedule;

/// 保留最近多少个已结束的任务。
pub const ENDED_KEPT: usize = 4_096;

/// 机器没按时回流时的等待原因，来自机器自己的状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stall {
    NoPower,
    OutputFull,
    Isolated,
    /// 机器正在做另一张订单。
    Busy,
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

// 工艺卡随任务冻结，换卡不改变已经发出的批次。
struct Execution {
    book: CardBook,
    claims: Claims,
    receipts: BTreeSet<Receipt>,
    return_limit: BTreeMap<(Medium, u32), u64>,
    /// 正在等的机器，与 `schedule` 里的登记一致。
    blocked: Vec<MachineId>,
}

#[derive(Default)]
pub struct Engine {
    pub book: CardBook,
    jobs: BTreeMap<JobId, Job>,
    ops: BTreeMap<u64, (JobId, Vec<Request>, Processor)>,
    active: BTreeMap<JobId, Execution>,
    /// 进行中的任务最多会退回和产出的总量，用来保证计数不溢出。
    owed: BTreeMap<(Medium, u32), u128>,
    /// 已结束的任务及其操作编号，按结束先后。
    ended: VecDeque<JobId>,
    job_ops: BTreeMap<JobId, u64>,
    schedule: Schedule,
    stalls: BTreeMap<MachineId, Stall>,
    /// 放不进网络的回流产物，留在这里，不销毁。
    pub overflow: BTreeMap<(Medium, u32), u64>,
    next_job: JobId,
    now: u64,
    /// 加工卡的产物只等外部回执，见 [`Engine::wait_for_machines`]。
    external: bool,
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
        self.schedule.stall(machine);
    }

    pub fn unstall(&mut self, machine: MachineId) {
        if self.stalls.remove(&machine).is_some() {
            self.schedule.unstall(machine);
        }
    }

    /// 预览：只读，不扣料、不占位。
    pub fn preview(&self, vault: &dyn Stock, requests: &[Request], chooser: &dyn Chooser) -> Plan {
        expand(&self.book, &vault.available(), requests, chooser)
    }

    /// 确认：重新核对库存和处理器，全部满足才扣料建任务。同一操作编号重试只返回原结果。
    pub fn submit(
        &mut self,
        op: u64,
        vault: &mut dyn Stock,
        requests: &[Request],
        chooser: &dyn Chooser,
        processor: Processor,
    ) -> Result<JobId, SubmitError> {
        if let Some((id, original, cpu)) = self.ops.get(&op) {
            return if original == requests && *cpu == processor {
                Ok(*id)
            } else {
                Err(SubmitError::NotConfirmable)
            };
        }
        let stock = vault.available();
        let (plan, mut claims, return_limit) =
            Expansion::new(&self.book, &stock, requests, chooser).compile();
        if !plan.confirmable() {
            return Err(SubmitError::NotConfirmable);
        }
        processor
            .check(plan.volume, plan.fluid_volume)
            .map_err(SubmitError::Capacity)?;
        let mut book = CardBook::new();
        for step in &plan.steps {
            let card = self
                .book
                .get(step.card)
                .ok_or(SubmitError::NotConfirmable)?;
            if self.now.checked_add(card.duration_ms).is_none() {
                return Err(SubmitError::NotConfirmable);
            }
            book.add(card.clone());
        }
        let id = self.next_job;
        let next = id.checked_add(1).ok_or(SubmitError::NotConfirmable)?;
        // available 与 extract 使用相同的写权限。单写入者在整个确认期间独占库网。
        if plan
            .used
            .iter()
            .any(|(res, n)| stock.get(res).is_none_or(|q| q < n))
        {
            return Err(SubmitError::StockChanged);
        }
        let mut job = Job::new(id, &plan, processor);
        if plan.steps.is_empty() {
            // 全部已有，无需搬运或暂扣库存。
            job.pool.clear();
            job.state = State::Done;
        } else {
            // 物理存储可能中途拆除，满仓时也必须能完整表示所有退料和产物。
            if !return_limit
                .iter()
                .all(|(&res, &n)| self.can_account(res, n))
            {
                return Err(SubmitError::NotConfirmable);
            }
            for (&(m, k), &n) in &plan.used {
                let taken = vault.extract(m, k, n);
                debug_assert_eq!(taken, n);
                claims.assign((m, k), n);
            }
            for (&res, &n) in &return_limit {
                *self.owed.entry(res).or_default() += u128::from(n);
            }
            self.schedule.touch(id);
            self.active.insert(
                id,
                Execution {
                    book,
                    claims,
                    receipts: BTreeSet::new(),
                    return_limit,
                    blocked: Vec::new(),
                },
            );
        }
        self.next_job = next;
        let ended = job.state != State::Running;
        self.jobs.insert(id, job);
        self.ops.insert(op, (id, requests.to_vec(), processor));
        self.job_ops.insert(id, op);
        if ended {
            self.retire(id);
        }
        self.issue_all();
        Ok(id)
    }

    /// 给受影响的任务发新批次，按任务编号升序。
    fn issue_all(&mut self) {
        while let Some(id) = self.schedule.next_ready() {
            let Some(exec) = self.active.get_mut(&id) else {
                continue;
            };
            let job = self.jobs.get_mut(&id).unwrap();
            let waited = std::mem::take(&mut exec.blocked);
            let first = job.next_batch;
            job.issue_ready(
                self.now,
                &exec.book,
                self.schedule.busy_mut(),
                Some(&mut exec.claims),
                &mut exec.blocked,
            );
            for f in job.flights.iter().filter(|f| f.batch >= first) {
                self.schedule.launch(id, f);
            }
            self.schedule.settle_waits(id, &waited, &exec.blocked);
        }
    }

    /// 任务结束后只在有限的一段历史里保留。
    fn retire(&mut self, id: JobId) {
        self.ended.push_back(id);
        if self.ended.len() > ENDED_KEPT {
            if let Some(old) = self.ended.pop_front() {
                self.jobs.remove(&old);
                if let Some(op) = self.job_ops.remove(&old) {
                    self.ops.remove(&op);
                }
            }
        }
    }

    /// 恢复后最早只能在当前时刻回流，不能追回受阻期间的加工时间。
    pub fn advance(&mut self, now: u64, vault: &mut dyn Stock) {
        if now < self.now {
            return;
        }
        self.settle(vault);
        self.issue_all();
        while let Some(due) = self.schedule.next_due() {
            let t = due.max(self.now);
            if t > now {
                break;
            }
            self.now = t;
            self.settle(vault);
            self.issue_all();
        }
        self.now = now;
    }

    /// 任务在等什么。
    pub fn wait_of(&self, id: JobId) -> Wait {
        let Some(job) = self.jobs.get(&id) else {
            return Wait::Nothing;
        };
        for f in &job.flights {
            let declared = f.due - f.start;
            if let Some(m) = f.machine {
                if self.now.saturating_sub(f.start) > declared.saturating_mul(3)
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
