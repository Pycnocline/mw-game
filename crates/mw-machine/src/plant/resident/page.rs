//! 本页上一次授权以来的有效供电时间只结算一次。
//! 熄火的行冻结，整批恰好完工的行转入待开工序列。
use super::super::{parallel::Cell, read_lock, Machine, ProductionRow};
use mw_power::{LoadReq, Wait};

struct Clock {
    served: u64,
    left: u64,
    duration: u64,
    on: bool,
    running: bool,
}

// 只读计数的起点与供电热数据分开，重排时不用搬动库存。
struct Stock {
    base: ProductionRow,
    first: u64,
    running: bool,
    items: (u32, u32),
    take: u32,
    give: u32,
    power: u64,
}

pub(super) struct Page {
    stock: Vec<Stock>,
    same_items: Option<(u32, u32)>,
    rows: Vec<Clock>,
    requests: Vec<LoadReq>,
    pub running: Vec<LoadReq>,
    pub starts: Vec<LoadReq>,
    pub dirty: bool,
    pub bound: u64,
    pub next: u64,
    pub grant: [usize; 2],
    changed: bool,
    pending: u64,
    previous: [usize; 2],
}

impl Page {
    pub fn collect(base: usize, cells: &[Cell]) -> Option<Self> {
        let mut bound = u64::MAX;
        let mut rows = Vec::with_capacity(cells.len());
        let mut stock = Vec::with_capacity(cells.len());
        let mut requests = Vec::with_capacity(cells.len());
        for cell in cells {
            let m = read_lock(cell);
            let id = base + rows.len();
            let req = m.request_window(id)??;
            let duration = m.candidate()?.0.duration_ms;
            if req.first_ms == 0 || duration == 0 {
                return None;
            }
            bound = bound
                .min(req.boundary_ms)
                .min((u64::MAX - m.energy_used) / req.load.demand);
            rows.push(Clock {
                served: 0,
                left: req.first_ms,
                duration,
                on: false,
                running: req.running,
            });
            let recipe = &m.order.as_ref()?.recipe;
            let items = req.cycle.items();
            stock.push(Stock {
                base: ProductionRow::read(id, &m, items),
                first: req.first_ms,
                running: req.running,
                items,
                take: recipe.inputs[0].1,
                give: recipe.outputs[0].1,
                power: req.load.demand,
            });
            requests.push(req.load);
        }
        let items = stock.first()?.items;
        let same_items = stock.iter().all(|s| s.items == items).then_some(items);
        Some(Self {
            same_items,
            rows,
            stock,
            requests,
            bound,
            running: Vec::with_capacity(cells.len()),
            starts: Vec::with_capacity(cells.len()),
            dirty: true,
            changed: true,
            pending: 0,
            previous: [0; 2],
            next: u64::MAX,
            grant: [0, 0],
        })
    }

    // 其他页有完工时，只累加本页时间。待本页完工或授权变化，才落实到各行。
    pub fn prepare(&mut self, elapsed: u64, full: bool) {
        self.pending += elapsed;
        self.previous = self.grant;
        self.dirty = self.changed || elapsed >= self.next;
        if !self.dirty {
            self.next -= elapsed;
            return;
        }
        self.settle(full);
        self.running.clear();
        self.starts.clear();
        for (row, req) in self.rows.iter().zip(&self.requests) {
            if row.running {
                self.running.push(*req);
            } else {
                self.starts.push(*req);
            }
        }
    }

    fn settle(&mut self, full: bool) {
        let elapsed = std::mem::take(&mut self.pending);
        if elapsed == 0 {
            return;
        }
        for row in &mut self.rows {
            if !row.on {
                continue;
            }
            row.served += elapsed;
            if elapsed >= row.left {
                // 全供时可直接跨越连续续批。限电时只推进至首个完工点。
                row.left = row.duration - (elapsed - row.left) % row.duration;
                row.running = full;
            } else {
                row.left -= elapsed;
            }
        }
    }

    pub fn apply(&mut self) {
        if !self.dirty {
            if self.grant == self.previous {
                return;
            }
            // 未到完工点，只须在改变供电位前结算旧授权。
            self.settle(false);
        }
        self.changed = false;
        self.next = u64::MAX;
        let mut left = self.grant;
        for row in &mut self.rows {
            let n = &mut left[usize::from(!row.running)];
            row.on = *n != 0;
            if row.on {
                *n -= 1;
                self.changed |= !row.running;
                row.running = true;
                self.next = self.next.min(row.left);
            }
        }
    }

    #[inline]
    pub fn read(&self, i: usize, elapsed: u64, items: (u32, u32)) -> Option<ProductionRow> {
        let stock = &self.stock[i];
        if items != stock.items {
            return None;
        }
        Some(Self::project(stock, &self.rows[i], elapsed + self.pending))
    }

    // 同一物品对的整页只核对一次编号。迭代器同时顺序访问两列和调用方的输出缓冲。
    pub fn read_into(&self, elapsed: u64, items: (u32, u32), rows: &mut [ProductionRow]) -> bool {
        if self.same_items != Some(items) {
            return false;
        }
        for ((s, c), out) in self.stock.iter().zip(&self.rows).zip(rows) {
            *out = Self::project(s, c, elapsed + self.pending);
        }
        true
    }

    #[inline]
    fn project(stock: &Stock, clock: &Clock, elapsed: u64) -> ProductionRow {
        let served = clock.served + if clock.on { elapsed } else { 0 };
        let done = if served < stock.first {
            0
        } else {
            1 + (served - stock.first) / clock.duration
        };
        // 首批可能在进入窗口之前就已扣料。断电时已开工批次仍占一个槽。
        let started = done + u64::from(clock.running) - u64::from(stock.running);
        let mut row = stock.base;
        row.energy_used += served * stock.power;
        row.next_seq += started;
        row.remaining_batches -= started;
        row.input -= stock.take * started as u32;
        row.output += stock.give * done as u32;
        row
    }

    // 以电耗为已经投影到旧对象的进度标记。合法窗口内功率恒正且没有其他写者。
    pub fn publish(&self, i: usize, elapsed: u64, machine: &mut Machine) {
        let clock = &self.rows[i];
        let committed =
            (machine.energy_used - self.stock[i].base.energy_used) / self.requests[i].demand;
        let served = clock.served + if clock.on { elapsed + self.pending } else { 0 };
        let dt = served - committed;
        if machine.batches.is_empty() && (clock.running || dt > 0) {
            machine.start(1);
        }
        if dt > 0 {
            machine.advance_window(dt, !clock.running, None);
        }
        machine.last_wait = if clock.on {
            Wait::None
        } else {
            Wait::SourceShort
        };
    }
}
