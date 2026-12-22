//! 从调度表里拆掉一条线，别的线不受打扰。
use super::FluidSchedule;

impl FluidSchedule {
    /// 去掉第 `id` 条线，其后的下标各减一，别的线照旧休眠或排队。
    /// 调用方要同时从线表里去掉它，并在改动它的两端之前调用。
    pub fn remove(&mut self, id: usize) {
        if id >= self.len() {
            return;
        }
        self.queue.drain_into(&mut self.woken);
        self.unstick(id);
        self.bells.remove(id);
        self.stuck.remove(id);
        self.seen.remove(id);
        self.started -= usize::from(id < self.started);
        for bell in &self.bells[id..] {
            bell.renumber();
        }
        for ids in self.due.values_mut().chain([&mut self.woken]) {
            ids.retain_mut(|i| {
                let keep = *i != id;
                *i -= usize::from(*i > id);
                keep
            });
        }
        self.due.retain(|_, ids| !ids.is_empty());
    }
}
