//! 本页上一次授权以来的有效供电时间只结算一次。
//! 熄火的行冻结，整批恰好完工的行转入待开工序列。
use super::super::{parallel::Cell, read_lock, Machine, ProductionRow};
use mw_power::{LoadReq, Wait};
use std::sync::Arc;
mod column;
mod grant;
mod projection;
use column::Periods;
pub(in crate::plant) use projection::Snapshot;

#[derive(Clone, Copy)]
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

pub(in crate::plant) struct Page {
    stock: Arc<Vec<Stock>>,
    cargo: Cargo,
    periods: Option<Periods>,
    pub(in crate::plant) same_items: Option<(u32, u32)>,
    pub(in crate::plant) stamp: Arc<()>,
    pub(in crate::plant) revision: u64,
    rows: Vec<Clock>,
    pub(super) requests: Vec<LoadReq>,
    pub running: Vec<LoadReq>,
    pub starts: Vec<LoadReq>,
    pub dirty: bool,
    pub bound: u64,
    pub next: u64,
    pub grant: [usize; 2],
    pub(super) counts: [usize; 2],
    pub(super) transfers: Vec<(usize, i32)>,
    pub(super) changed: bool,
    pending: u64,
    previous: [usize; 2],
    waits: Vec<Wait>,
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
            periods: Periods::collect(&stock, &rows),
            same_items,
            stamp: Arc::new(()),
            revision: 0,
            rows,
            stock: Arc::new(stock),
            cargo: Cargo::default(),
            requests,
            bound,
            running: Vec::with_capacity(cells.len()),
            starts: Vec::with_capacity(cells.len()),
            dirty: true,
            changed: true,
            pending: 0,
            previous: [0; 2],
            waits: Vec::new(),
            next: u64::MAX,
            grant: [0, 0],
            counts: [0; 2],
            transfers: Vec::new(),
        })
    }

    // 满供期间，只有恰在终点完工的设备进入开工队列。初次在窗口起点
    // 求解时沿用原在制位。同一时刻再次求解时，上次开工已全部变成在制。
    pub(super) fn request_order(&self, at: Option<u64>) -> impl Iterator<Item = (u64, bool)> + '_ {
        self.stock.iter().zip(&self.rows).map(move |(s, c)| {
            let start = match at {
                None => false,
                Some(0) => !s.running,
                Some(t) => t >= s.first && (t - s.first) % c.duration == 0,
            };
            (s.power, start)
        })
    }

    // 其他页有完工时，只累加本页时间。待本页完工或授权变化，才落实到各行。
    pub fn prepare(&mut self, elapsed: u64, full: bool, compact: bool) {
        self.transfers.clear();
        self.pending += elapsed;
        // 等额、无局部限流时，上一轮获准开工的申请现在全是在制。
        // 在此之前不能重排。若还没有完工，直接平移两组计数即可。
        if compact && self.changed && self.grant[1] != 0 {
            let started = self.grant[1];
            self.counts[0] += started;
            self.counts[1] -= started;
            self.grant = [self.grant[0] + started, 0];
            self.changed = false;
        }
        self.previous = self.grant;
        self.dirty = self.changed || elapsed >= self.next;
        if !self.dirty {
            self.next -= elapsed;
            return;
        }
        if compact && self.previous == [self.rows.len(), 0] {
            self.prepare_powered(full);
            return;
        }
        self.settle(full);
        if compact {
            let n = self.rows.iter().filter(|row| row.running).count();
            self.counts = [n, self.rows.len() - n];
            return;
        }
        self.running.clear();
        self.starts.clear();
        for (row, req) in self.rows.iter().zip(&self.requests) {
            if row.running {
                self.running.push(*req);
            } else {
                self.starts.push(*req);
            }
        }
        self.counts = [self.running.len(), self.starts.len()];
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
                // 满供或已证明原位续批时可跨越多个完工点。
                row.left = row.duration - (elapsed - row.left) % row.duration;
                row.running = full;
            } else {
                row.left -= elapsed;
            }
        }
    }

    // 同一供电状态内的自然续批可由时钟复原。断电、复电、进出货要另发基点。
    fn mark_changed(&mut self) {
        self.revision = self.revision.checked_add(1).unwrap_or_else(|| {
            self.stamp = Arc::new(());
            0
        });
    }

    #[inline]
    pub fn read(&self, i: usize, elapsed: u64, items: (u32, u32)) -> Option<ProductionRow> {
        let stock = &self.stock[i];
        if items != stock.items {
            return None;
        }
        Some(Self::project(
            stock,
            &self.rows[i],
            elapsed + self.pending,
            self.cargo.at(i),
        ))
    }

    // 同一物品对的整页只核对一次编号。迭代器同时顺序访问两列和调用方的输出缓冲。
    pub fn read_into(&self, elapsed: u64, items: (u32, u32), rows: &mut [ProductionRow]) -> bool {
        if self.same_items != Some(items) {
            return false;
        }
        if let Some(periods) = &self.periods {
            periods.read(
                &self.stock[0],
                self.rows[0].served + elapsed + self.pending,
                rows,
            );
            return true;
        }
        for (i, ((s, c), out)) in self.stock.iter().zip(&self.rows).zip(rows).enumerate() {
            *out = Self::project(s, c, elapsed + self.pending, self.cargo.at(i));
        }
        true
    }

    #[inline]
    fn project(
        stock: &Stock,
        clock: &Clock,
        elapsed: u64,
        [received, shipped]: [u64; 2],
    ) -> ProductionRow {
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
        row.input = (u64::from(row.input) + received - u64::from(stock.take) * started) as u32;
        row.output = (u64::from(row.output) + u64::from(stock.give) * done - shipped) as u32;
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
        machine.last_wait = if let Some(wait) = self.waits.get(i) {
            *wait
        } else if clock.on {
            Wait::None
        } else {
            Wait::SourceShort
        };
    }
}

// 生产基线保持不可变。只有货运所在页的收发计数列需要写时复制。
#[derive(Clone, Default)]
struct Cargo(Option<Arc<Vec<[u64; 2]>>>);

impl Cargo {
    #[inline]
    fn at(&self, i: usize) -> [u64; 2] {
        self.0.as_ref().map_or([0; 2], |rows| rows[i])
    }
}
