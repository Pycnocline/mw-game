//! 制作引擎的登记簿：到期时刻的最小堆、机器占用，以及谁在等哪台机器。
//!
//! 任务能发新批次只有两种起因：自己的产物回流或刚提交，或它等着的机器空了出来。
//! 登记这两种起因，就不必在每个事件时刻查看全部任务。

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};

use crate::card::MachineId;
use crate::job::{Flight, JobId};

/// 到期时刻、任务、批号、所占机器。
type Due = (u64, JobId, u64, Option<MachineId>);

#[derive(Default)]
pub(super) struct Schedule {
    due: BinaryHeap<Reverse<Due>>,
    /// 在加工的批次所占的机器，一台一批。
    flying: BTreeSet<MachineId>,
    /// 停机期间到期、暂时离开堆的批次。
    parked: BTreeMap<MachineId, Due>,
    stalled: BTreeSet<MachineId>,
    /// `flying` 与 `stalled` 的并集。
    busy: BTreeSet<MachineId>,
    waiting: BTreeMap<MachineId, BTreeSet<JobId>>,
    /// 本轮要处理的任务。
    ready: BTreeSet<JobId>,
    /// 上一轮之后空出来的机器。
    freed: BTreeSet<MachineId>,
}

impl Schedule {
    /// 任务刚提交，或有产物回流。
    pub fn touch(&mut self, id: JobId) {
        self.ready.insert(id);
    }

    /// 停机期间到期的批次不回流，恢复后重新排队。
    pub fn stall(&mut self, m: MachineId) {
        self.stalled.insert(m);
        self.busy.insert(m);
        self.freed.remove(&m);
    }

    pub fn unstall(&mut self, m: MachineId) {
        self.stalled.remove(&m);
        self.due.extend(self.parked.remove(&m).map(Reverse));
        if !self.flying.contains(&m) {
            self.free(m);
        }
    }

    fn free(&mut self, m: MachineId) {
        self.busy.remove(&m);
        self.freed.insert(m);
    }

    pub fn busy_mut(&mut self) -> &mut BTreeSet<MachineId> {
        &mut self.busy
    }

    /// 发出一批。机器已由发批过程记入占用。
    pub fn launch(&mut self, id: JobId, f: &Flight) {
        self.due.push(Reverse((f.due, id, f.batch, f.machine)));
        self.flying.extend(f.machine);
    }

    /// 一批的产物收齐了。
    pub fn land(&mut self, machine: Option<MachineId>) {
        if let Some(m) = machine {
            self.flying.remove(&m);
            self.parked.remove(&m);
            if !self.stalled.contains(&m) {
                self.free(m);
            }
        }
    }

    /// 最早的到期时刻，不含停机的机器。
    pub fn next_due(&mut self) -> Option<u64> {
        while let Some(&Reverse(due)) = self.due.peek() {
            match due.3.filter(|m| self.stalled.contains(m)) {
                None => return Some(due.0),
                Some(m) => self.parked.insert(m, due),
            };
            self.due.pop();
        }
        None
    }

    /// 取出 `now` 及之前到期的全部批次。提前确认过的批次也可能在内。
    pub fn take_due(&mut self, now: u64) -> BTreeSet<(JobId, u64)> {
        let mut out = BTreeSet::new();
        while self.next_due().is_some_and(|t| t <= now) {
            if let Some(Reverse((_, id, batch, _))) = self.due.pop() {
                out.insert((id, batch));
            }
        }
        out
    }

    /// 本轮下一个可能发出新批次的任务，编号升序。
    pub fn next_ready(&mut self) -> Option<JobId> {
        for m in std::mem::take(&mut self.freed) {
            self.call(m);
        }
        self.ready.pop_first()
    }

    /// 机器空着就叫编号最小的等待者。它没用上时再叫下一个。
    fn call(&mut self, m: MachineId) {
        if !self.busy.contains(&m) {
            self.ready
                .extend(self.waiting.get(&m).and_then(BTreeSet::first));
        }
    }

    /// 任务处理完：不再等 `before` 里的机器，改等 `now` 里的。
    pub fn settle_waits(&mut self, id: JobId, before: &[MachineId], now: &[MachineId]) {
        for m in before {
            if let Some(w) = self.waiting.get_mut(m) {
                w.remove(&id);
                if w.is_empty() {
                    self.waiting.remove(m);
                }
            }
        }
        for &m in now {
            self.waiting.entry(m).or_default().insert(id);
        }
        for &m in before {
            self.call(m);
        }
    }

    /// 没有在加工的批次，也没有任务在等。
    #[cfg(test)]
    pub fn is_idle(&self) -> bool {
        let empty = self.due.is_empty() && self.flying.is_empty() && self.parked.is_empty();
        empty && self.waiting.is_empty() && self.ready.is_empty()
    }
}
