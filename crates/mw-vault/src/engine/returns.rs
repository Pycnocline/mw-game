use super::{Engine, JobId, Medium, Receipt, State, Vault};

impl Engine {
    pub(super) fn settle(&mut self, vault: &mut Vault) {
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

    /// 外部供料口确认某个完整输出槽已回流。超额部分归公，错误凭据和
    /// 早到、未足量、重复的回执不入账。非任务的实物直接用 Vault::insert。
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

    pub(super) fn can_account(&self, res: (Medium, u32), qty: u64) -> bool {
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

    /// 未发批次释放预留，已发批次继续加工，产物进公共存储。重复撤单不退料。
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
