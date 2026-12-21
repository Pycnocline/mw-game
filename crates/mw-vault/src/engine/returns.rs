use super::{Engine, JobId, Medium, Receipt, State};
use crate::card::CardKind;
use crate::vault::Stock;

impl Engine {
    /// 结算此刻到期的批次，按任务编号、再按批号升序。
    pub(super) fn settle(&mut self, vault: &mut dyn Stock) {
        let due = self.schedule.take_due(self.now);
        let mut done = due.into_iter().peekable();
        while let Some((id, batch)) = done.next() {
            let flight = self.jobs.get(&id).and_then(|j| {
                let f = j.flights.iter().find(|f| f.batch == batch)?;
                self.active.get(&id)?.book.get(f.card)
            });
            // 已由外部供料口提前确认的批次不在了。
            if let Some(card) = flight.filter(|c| !self.external || c.kind != CardKind::Process) {
                let outputs = card.outputs.clone();
                for (i, o) in outputs.into_iter().enumerate() {
                    let r = Receipt {
                        job: id,
                        batch,
                        output: i as u32,
                    };
                    self.credit(r, o.medium, o.key, o.qty, vault);
                }
            }
            if done.peek().is_none_or(|next| next.0 != id) {
                self.finish(id, vault);
            }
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
        vault: &mut dyn Stock,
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
        vault: &mut dyn Stock,
    ) -> bool {
        let Some(exec) = self.active.get_mut(&r.job) else {
            return false;
        };
        let job = self.jobs.get_mut(&r.job).unwrap();
        let Some(f) = job.flights.iter().find(|f| f.batch == r.batch) else {
            return false;
        };
        let card = exec.book.get(f.card).unwrap();
        // 接真实机器时，时长只是估计，机器早做完就早收。
        let early = f.due > self.now && !(self.external && card.kind == CardKind::Process);
        let outputs = &card.outputs;
        let Some(out) = outputs.get(r.output as usize) else {
            return false;
        };
        if early || out.medium != medium || out.key != key || qty < out.qty {
            return false;
        }
        if !exec.receipts.insert(r) {
            return false;
        }

        // 多产物的批次可以分几次回流，先到的部分就可能够发下一批。
        self.schedule.touch(r.job);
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
            let machine = f.machine;
            job.flights.retain(|f| f.batch != r.batch);
            self.schedule.land(machine);
        }
        if public > 0 {
            self.hand_to_vault(medium, key, public, vault);
        }
        true
    }

    pub(super) fn can_account(&self, res: (Medium, u32), qty: u64) -> bool {
        let held = self.overflow.get(&res).copied().unwrap_or_default();
        let owed = self.owed.get(&res).copied().unwrap_or_default();
        owed + u128::from(held) + u128::from(qty) <= u128::from(u64::MAX)
    }

    pub(super) fn hand_to_vault(
        &mut self,
        medium: Medium,
        key: u32,
        qty: u64,
        vault: &mut dyn Stock,
    ) {
        let dep = vault.insert(medium, key, qty);
        if dep.rest > 0 {
            *self.overflow.entry((medium, key)).or_insert(0) += dep.rest;
        }
    }

    pub(super) fn finish(&mut self, id: JobId, vault: &mut dyn Stock) {
        let Some(job) = self.jobs.get_mut(&id).filter(|j| j.finished()) else {
            return;
        };
        let Some(exec) = self.active.remove(&id) else {
            return;
        };
        self.schedule.settle_waits(id, &exec.blocked, &[]);
        for (res, n) in exec.return_limit {
            if let Some(owed) = self.owed.get_mut(&res) {
                *owed -= u128::from(n);
                if *owed == 0 {
                    self.owed.remove(&res);
                }
            }
        }
        if job.state == State::Running {
            job.state = State::Done;
            for ((m, k), n) in std::mem::take(&mut job.pool) {
                self.hand_to_vault(m, k, n, vault);
            }
        }
        self.retire(id);
    }

    /// 未发批次释放预留，已发批次继续加工，产物进公共存储。重复撤单不退料。
    pub fn cancel(&mut self, id: JobId, vault: &mut dyn Stock) -> bool {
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
