//! 逐个扫描全部任务的参照实现，只供测试核对 [`Engine`] 的每一步。

use super::*;
use crate::vault::Vault;

pub struct Oracle {
    pub book: CardBook,
    pub jobs: BTreeMap<JobId, Job>,
    active: BTreeMap<JobId, Execution>,
    stalls: BTreeMap<MachineId, Stall>,
    pub overflow: BTreeMap<(Medium, u32), u64>,
    next_job: JobId,
    now: u64,
}

impl Oracle {
    pub fn new(book: CardBook) -> Self {
        Self {
            book,
            jobs: BTreeMap::new(),
            active: BTreeMap::new(),
            stalls: BTreeMap::new(),
            overflow: BTreeMap::new(),
            next_job: 0,
            now: 0,
        }
    }

    pub fn stall(&mut self, machine: MachineId, why: Stall) {
        self.stalls.insert(machine, why);
    }

    pub fn unstall(&mut self, machine: MachineId) {
        self.stalls.remove(&machine);
    }

    pub fn submit(
        &mut self,
        vault: &mut Vault,
        requests: &[Request],
        chooser: &dyn Chooser,
        processor: Processor,
    ) -> Option<JobId> {
        let stock = vault.available();
        let (plan, mut claims, return_limit) =
            Expansion::new(&self.book, &stock, requests, chooser).compile();
        let fits = processor.check(plan.volume, plan.fluid_volume).is_ok();
        if !plan.confirmable() || !fits {
            return None;
        }
        let mut book = CardBook::new();
        for step in &plan.steps {
            book.add(self.book.get(step.card)?.clone());
        }
        let id = self.next_job;
        let mut job = Job::new(id, &plan, processor);
        if plan.steps.is_empty() {
            job.pool.clear();
            job.state = State::Done;
        } else {
            if !return_limit
                .iter()
                .all(|(&res, &n)| self.can_account(res, n))
            {
                return None;
            }
            for (&(m, k), &n) in &plan.used {
                vault.extract(m, k, n);
                claims.assign((m, k), n);
            }
            let exec = Execution {
                book,
                claims,
                receipts: BTreeSet::new(),
                return_limit,
                blocked: Vec::new(),
            };
            self.active.insert(id, exec);
        }
        self.next_job += 1;
        self.jobs.insert(id, job);
        self.issue_all();
        Some(id)
    }

    fn issue_all(&mut self) {
        let mut busy: BTreeSet<MachineId> = self.stalls.keys().copied().collect();
        for id in self.active.keys() {
            busy.extend(self.jobs[id].flights.iter().filter_map(|f| f.machine));
        }
        for (id, exec) in &mut self.active {
            let job = self.jobs.get_mut(id).unwrap();
            job.issue_ready(
                self.now,
                &exec.book,
                &mut busy,
                Some(&mut exec.claims),
                &mut Vec::new(),
            );
        }
    }

    pub fn advance(&mut self, now: u64, vault: &mut Vault) {
        if now < self.now {
            return;
        }
        self.settle(vault);
        self.issue_all();
        loop {
            let due = self
                .active
                .keys()
                .flat_map(|id| self.jobs[id].flights.iter())
                .filter(|f| !f.machine.is_some_and(|m| self.stalls.contains_key(&m)))
                .map(|f| f.due.max(self.now))
                .filter(|&d| d <= now)
                .min();
            let Some(t) = due else { break };
            self.now = t;
            self.settle(vault);
            self.issue_all();
        }
        self.now = now;
    }

    fn settle(&mut self, vault: &mut Vault) {
        let ids: Vec<_> = self.active.keys().copied().collect();
        for id in ids {
            let done: Vec<_> = self.jobs[&id]
                .flights
                .iter()
                .filter(|f| {
                    f.due <= self.now && !f.machine.is_some_and(|m| self.stalls.contains_key(&m))
                })
                .copied()
                .collect();
            for f in done {
                let outputs = self.active[&id].book.get(f.card).unwrap().outputs.clone();
                for (i, o) in outputs.into_iter().enumerate() {
                    let r = Receipt {
                        job: id,
                        batch: f.batch,
                        output: i as u32,
                    };
                    self.credit(r, o.medium, o.key, o.qty, vault);
                }
            }
            self.finish(id, vault);
        }
    }

    pub fn receive(
        &mut self,
        r: Receipt,
        medium: Medium,
        key: u32,
        qty: u64,
        vault: &mut Vault,
    ) -> bool {
        let Some(expected) = self.active.get(&r.job).and_then(|exec| {
            let flight = self.jobs[&r.job]
                .flights
                .iter()
                .find(|f| f.batch == r.batch)?;
            exec.book.get(flight.card)?.outputs.get(r.output as usize)
        }) else {
            return false;
        };
        if qty > expected.qty && !self.can_account((medium, key), qty - expected.qty) {
            return false;
        }
        if !self.credit(r, medium, key, qty, vault) {
            return false;
        }
        self.finish(r.job, vault);
        self.issue_all();
        true
    }

    fn credit(
        &mut self,
        r: Receipt,
        medium: Medium,
        key: u32,
        qty: u64,
        vault: &mut Vault,
    ) -> bool {
        let Some(exec) = self.active.get_mut(&r.job) else {
            return false;
        };
        let job = self.jobs.get_mut(&r.job).unwrap();
        let Some(f) = job.flights.iter().find(|f| f.batch == r.batch) else {
            return false;
        };
        let outputs = &exec.book.get(f.card).unwrap().outputs;
        let Some(out) = outputs.get(r.output as usize) else {
            return false;
        };
        if f.due > self.now || out.medium != medium || out.key != key || qty < out.qty {
            return false;
        }
        if !exec.receipts.insert(r) {
            return false;
        }

        let mut public = qty;
        if job.state == State::Running {
            let res = (medium, key);
            *job.pool.entry(res).or_default() += out.qty;
            exec.claims.assign(res, out.qty);
            public -= out.qty;
        }
        // 只保留仍在飞行中的回执。已完工的批号不会复用。
        if (0..outputs.len() as u32).all(|output| exec.receipts.contains(&Receipt { output, ..r }))
        {
            for output in 0..outputs.len() as u32 {
                exec.receipts.remove(&Receipt { output, ..r });
            }
            job.flights.retain(|f| f.batch != r.batch);
        }
        if public > 0 {
            self.hand_to_vault(medium, key, public, vault);
        }
        true
    }

    fn can_account(&self, res: (Medium, u32), qty: u64) -> bool {
        let held = self.overflow.get(&res).copied().unwrap_or_default();
        self.active
            .values()
            .try_fold(u64::MAX - held, |left, exec| {
                left.checked_sub(exec.return_limit.get(&res).copied().unwrap_or_default())
            })
            .is_some_and(|left| left >= qty)
    }

    fn hand_to_vault(&mut self, medium: Medium, key: u32, qty: u64, vault: &mut Vault) {
        let dep = vault.insert(medium, key, qty);
        if dep.rest > 0 {
            *self.overflow.entry((medium, key)).or_insert(0) += dep.rest;
        }
    }

    fn finish(&mut self, id: JobId, vault: &mut Vault) {
        let job = self.jobs.get_mut(&id).unwrap();
        if !job.finished() {
            return;
        }
        self.active.remove(&id);
        if job.state == State::Running {
            job.state = State::Done;
            for ((m, k), n) in std::mem::take(&mut job.pool) {
                self.hand_to_vault(m, k, n, vault);
            }
        }
    }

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
        self.finish(id, vault);
        true
    }
}
