//! 顺序全算：大半元件都在动时，按编号从头算到尾，比逐个查“谁变了”更省。
//!
//! 每个元件的延时存成一个移位队列，每步固定做同样几件事：取出到期输出、归并网的强度、求值、推入队尾。
//! 不用时间轮、驱动计数和待算名单，它们在离开全算时重建。两种算法逐步结果相同。

use crate::step::SLOTS;
use crate::{driver_ref, net_ref, Circuit, Pending, NONE};

impl Circuit {
    /// 换成全算：把时间轮里的变化排进各元件的队列。
    pub(crate) fn enter_sweep(&mut self) {
        self.sweeping = true;
        let t = &mut self.drivers;
        for i in 0..t.cell.len() {
            // 每四位一份，先假定一直是现在的输出。
            t.pipe[i] = u32::from(self.value[driver_ref(i as u32) as usize]) * 0x1111_1111;
        }
        for ahead in 0..SLOTS as u64 {
            let slot = (self.now + ahead) % SLOTS as u64;
            for p in self.wheel[slot as usize].drain(..) {
                let i = p.driver as usize;
                if t.gen[i] == p.gen && ahead < 8 {
                    let keep = (1u32 << (4 * ahead)) - 1;
                    let tail = (u32::from(p.level) * 0x1111_1111) & !keep;
                    t.pipe[i] = t.pipe[i] & keep | tail;
                }
            }
        }
        // 队列只有延时那么长，多出的位清零，之后才能直接并上新值。
        for (pipe, &delay) in t.pipe.iter_mut().zip(&t.delay) {
            if delay < 8 {
                *pipe &= (1 << (4 * delay)) - 1;
            }
        }
    }

    /// 换回按名单算。不在全算时什么也不做。
    pub(crate) fn leave_sweep(&mut self) {
        if !std::mem::replace(&mut self.sweeping, false) {
            return;
        }
        for net in &mut self.nets {
            net.count = Default::default();
        }
        for d in 0..self.drivers.cell.len() as u32 {
            let i = d as usize;
            let mut level = self.value[driver_ref(d) as usize];
            for net in self.drivers.feeds[i].into_iter().filter(|&n| n != NONE) {
                self.nets[net as usize].count[level as usize] += 1;
                self.touch(net);
            }
            for ahead in 0..u64::from(self.drivers.delay[i]) {
                let next = (self.drivers.pipe[i] >> (4 * ahead)) as u8 & 15;
                if next != level {
                    level = next;
                    let slot = (self.now + ahead) % SLOTS as u64;
                    let gen = self.drivers.gen[i];
                    self.wheel[slot as usize].push(Pending {
                        driver: d,
                        gen,
                        level,
                    });
                }
            }
            // 上一步之后信号源可能又变过，全部重看一遍最简单，也只发生在切换时。
            self.mark_driver(d);
        }
        for s in 0..self.sinks.cell.len() as u32 {
            self.mark_sink(s);
        }
    }

    /// 全算一步，返回输出有变化的元件数。
    pub(crate) fn sweep(&mut self) -> usize {
        let n = self.drivers.cell.len();
        let nets = self.nets.len();
        for net in 0..nets as u32 {
            self.value[net_ref(net) as usize] = 0;
        }
        let t = &mut self.drivers;
        for i in 0..n {
            let at = driver_ref(i as u32) as usize;
            if t.delay[i] == 0 {
                let level = self.value[at];
                for net in t.feeds[i] {
                    let v = &mut self.value[net_ref(net) as usize];
                    *v = level.max(*v);
                }
                continue;
            }
            let level = t.pipe[i] as u8 & 15;
            if self.value[at] != level {
                self.value[at] = level;
                if t.flips[i] == 0 {
                    self.flipped.push((i as u32) << 1);
                }
                t.flips[i] = t.flips[i].saturating_add(1);
            }
            let v = &mut self.value[net_ref(t.feeds[i][0]) as usize];
            *v = level.max(*v);
        }
        self.value[NONE as usize] = 0;
        let mut busy = 0;
        for i in 0..n {
            let delay = t.delay[i];
            if delay == 0 {
                continue;
            }
            let [a, l, r] = t.input[i].map(|r| self.value[r as usize]);
            let level = t.op[i].eval(a, l, r, t.goal[i]);
            busy += usize::from(level != t.goal[i]);
            t.goal[i] = level;
            t.pipe[i] = (t.pipe[i] >> 4) | (u32::from(level) << (4 * (delay - 1)));
        }
        self.evaluated = n;
        self.changes.clear();
        self.port_changes.clear();
        if self.sink_order.len() != self.sinks.cell.len() {
            self.sink_order = (0..self.sinks.cell.len() as u32).collect();
            let (cells, faces) = (&self.sinks.cell, &self.sinks.face);
            self.sink_order
                .sort_unstable_by_key(|&s| (cells[s as usize], faces[s as usize]));
        }
        let order = std::mem::take(&mut self.sink_order);
        for &s in &order {
            self.report_sink(s as usize);
        }
        self.sink_order = order;
        busy
    }
}
