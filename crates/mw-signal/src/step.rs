//! 推进一步：先落实到期输出，再定网的强度，然后算元件，最后报受控端的变化。

use crate::port::WHOLE;
use crate::{driver_ref, net_ref, Change, Circuit, Pending, Readers, MAX_DELAY, NONE};

/// 时间轮格数，大于最长延时。
pub(crate) const SLOTS: usize = MAX_DELAY as usize + 1;

impl Circuit {
    /// 推进一步，返回输入变了的受控端，按坐标升序。
    pub fn step(&mut self) -> &[Change] {
        self.settle();
        let n = self.drivers.cell.len();
        if self.sweeping {
            let busy = self.sweep();
            self.now += 1;
            // 进出全算各要整理一遍，留出余量免得来回切换。
            if busy * 16 < n {
                self.leave_sweep();
            }
            return &self.changes;
        }
        self.wheel.resize_with(SLOTS, Vec::new);
        let slot = (self.now % SLOTS as u64) as usize;
        let mut due = std::mem::take(&mut self.wheel[slot]);
        for p in due.drain(..) {
            if self.drivers.gen[p.driver as usize] == p.gen {
                self.drive(p.driver, p.level);
            }
        }
        self.wheel[slot] = due;
        self.refresh_nets();
        let busy = self.evaluate();
        self.report();
        self.now += 1;
        // 连续几步都很忙才换成全算，摆放引起的一次性重算不算忙。
        self.busy_steps = if n >= 64 && busy * 8 > n {
            self.busy_steps + 1
        } else {
            0
        };
        if self.busy_steps >= 4 {
            self.busy_steps = 0;
            self.enter_sweep();
        }
        &self.changes
    }

    /// 让驱动件 `d` 的输出变为 `level`，它驱动的网留到定强度时一并处理。
    pub(crate) fn drive(&mut self, d: u32, level: u8) {
        let i = d as usize;
        let old = std::mem::replace(&mut self.value[driver_ref(d) as usize], level);
        if old == level {
            return;
        }
        let flips = &mut self.drivers.flips[i];
        if *flips == 0 {
            self.flipped.push(d << 1);
        }
        *flips = flips.saturating_add(1);
        if self.sweeping {
            return;
        }
        for net in self.drivers.feeds[i] {
            if net != NONE {
                let count = &mut self.nets[net as usize].count;
                count[old as usize] -= 1;
                count[level as usize] += 1;
                self.touch(net);
            }
        }
        let list = std::mem::take(&mut self.drivers.readers[i]);
        self.wake(&list);
        self.drivers.readers[i] = list;
    }

    pub(crate) fn touch(&mut self, net: u32) {
        if !std::mem::replace(&mut self.net_marked[net as usize], true) {
            self.touched.push(net);
        }
    }

    pub(crate) fn mark_driver(&mut self, d: u32) {
        if !std::mem::replace(&mut self.drivers.marked[d as usize], true) {
            self.dirty.push(d);
        }
    }

    pub(crate) fn mark_sink(&mut self, s: u32) {
        if !std::mem::replace(&mut self.sinks.marked[s as usize], true) {
            self.dirty_sinks.push(s);
        }
    }

    /// 唤醒读者。名单可能过期，多算一次不影响结果。
    fn wake(&mut self, readers: &Readers) {
        for &r in &readers.list {
            if r & 1 == 1 {
                self.mark_sink(r >> 1);
            } else {
                self.mark_driver(r >> 1);
            }
        }
    }

    pub(crate) fn refresh_nets(&mut self) {
        let mut touched = std::mem::take(&mut self.touched);
        for net in touched.drain(..) {
            let i = net as usize;
            self.net_marked[i] = false;
            let level = self.nets[i].count.iter().rposition(|&c| c > 0).unwrap_or(0) as u8;
            if std::mem::replace(&mut self.value[net_ref(net) as usize], level) != level {
                let list = std::mem::take(&mut self.nets[i].readers);
                self.wake(&list);
                self.nets[i].readers = list;
            }
        }
        self.touched = touched;
    }

    /// 算名单上的元件，返回输出有变化的个数。
    fn evaluate(&mut self) -> usize {
        let mut busy = 0;
        let mut dirty = std::mem::take(&mut self.dirty);
        self.evaluated = dirty.len();
        for d in dirty.drain(..) {
            let i = d as usize;
            self.drivers.marked[i] = false;
            // 延时为 0 的是信号源或空槽。
            let delay = self.drivers.delay[i];
            if delay == 0 {
                continue;
            }
            let [a, l, r] = self.drivers.input[i].map(|r| self.value[r as usize]);
            let held = self.drivers.goal[i];
            let level = self.drivers.op[i].eval(a, l, r, held);
            if level != held {
                busy += 1;
                self.drivers.goal[i] = level;
                let slot = (self.now + u64::from(delay)) % SLOTS as u64;
                self.wheel[slot as usize].push(Pending {
                    driver: d,
                    gen: self.drivers.gen[i],
                    level,
                });
            }
        }
        self.dirty = dirty;
        busy
    }

    fn report(&mut self) {
        self.changes.clear();
        self.port_changes.clear();
        let mut dirty = std::mem::take(&mut self.dirty_sinks);
        for s in dirty.drain(..) {
            self.sinks.marked[s as usize] = false;
            self.report_sink(s as usize);
        }
        self.dirty_sinks = dirty;
        self.changes.sort_unstable();
        self.port_changes.sort_unstable();
    }

    pub(crate) fn report_sink(&mut self, i: usize) {
        if !self.sinks.used[i] {
            return;
        }
        if self.sinks.face[i] != WHOLE {
            return self.report_port(i);
        }
        let levels = self.sinks.input[i].map(|r| self.value[r as usize]);
        let new = levels.into_iter().fold(0, u8::max);
        let old = std::mem::replace(&mut self.sinks.level[i], new);
        if old != new {
            let flips = &mut self.sinks.flips[i];
            if *flips == 0 {
                self.flipped.push(((i as u32) << 1) | 1);
            }
            *flips = flips.saturating_add(1);
            let cell = self.sinks.cell[i];
            self.changes.push(Change { cell, old, new });
        }
    }
}
