//! 同相区间内以连续数值为准。旧机器保存静态配方、端口和非活动槽。
//! 持有外部句柄期间停用借用视图，重新配电前完成未同步块的回写。
use super::parallel::Cell;
use super::window::Delta;
use super::{read_lock, write_lock, Machine, ProductionOverview, ProductionRow};
use crate::{batches::Batches, machine::Order, Inventory, ItemId, MachineState};
use mw_power::{PageExecutor, Wait};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

const BLOCK: usize = 32;

impl ProductionRow {
    // Both compatibility reads and save records apply exactly the same
    // absolute counters. A batch already published has its room reserved.
    fn project(
        &self,
        d: Delta,
        previous: u64,
        order: &Order,
        batches: &mut Batches,
        input: &mut Inventory,
        output: &mut Inventory,
    ) {
        let starting = batches.is_empty();
        if starting {
            *batches = Batches::single(
                order,
                self.next_seq - 1,
                d.progress,
                d.mode,
                (d.input.0, d.take),
                (d.output.0, d.reserved),
            );
        } else {
            let (seq, progress) = batches.clock();
            *seq = self.next_seq - 1;
            *progress = d.progress;
        }
        if previous != self.next_seq {
            input.sync_stock(d.input.0, self.input, 0);
            output.sync_stock(
                d.output.0,
                self.output,
                if starting { d.reserved } else { 0 },
            );
        }
    }

    fn step(&mut self, d: Delta) {
        self.energy_used += d.energy;
        self.next_seq += d.renewals;
        self.remaining_batches -= d.renewals;
        self.input -= d.input.1;
        self.output += d.output.1;
    }

    fn start(&mut self, d: Delta) {
        self.next_seq += 1;
        self.remaining_batches -= 1;
        self.input -= d.take;
    }
}

pub(super) struct Dense {
    rows: Vec<ProductionRow>,
    extra_stock: bool,
    limit: usize,
    // 本区间内物品、进度和预留量相同，无需逐台重复存储。
    last: Delta,
    // 兼容视图的标记与生产数据分开。只读数值时无须访问任何标记。
    published: OnceLock<Vec<OnceLock<()>>>,
}

impl Dense {
    pub(super) fn start(
        cells: &[Cell],
        prepared: Option<(Vec<ProductionRow>, bool)>,
        limit: usize,
        d: Delta,
        pool: &impl PageExecutor,
        size: usize,
    ) -> Self {
        let (rows, extra_stock) = if let Some((mut rows, extra_stock)) = prepared {
            // 注册证明没有在制批次。先按电网给出的前缀开工，尾部库存保持原值。
            pool.for_each(&mut rows[..limit], size, |_, page| {
                for row in page {
                    row.start(d);
                    row.step(d);
                }
            });
            (rows, extra_stock)
        } else {
            // 重接后可能已有在制，也可能仅未获电的机器使用不同配方。
            let extra = AtomicBool::new(false);
            let rows = pool.generate(cells.len(), size, |id| {
                let m = read_lock(&cells[id]);
                let items = (d.input.0, d.output.0);
                if ProductionRow::has_other_stock(&m, items) {
                    extra.store(true, Ordering::Relaxed);
                }
                let mut row = ProductionRow::read(id, &m, items);
                if id < limit {
                    if m.batches.is_empty() {
                        row.start(d);
                    }
                    row.step(d);
                }
                row
            });
            (rows, extra.into_inner())
        };
        Self {
            rows,
            extra_stock,
            limit,
            last: d,
            published: OnceLock::new(),
        }
    }

    pub(super) fn overview(&self) -> Option<ProductionOverview<'_>> {
        (!self.extra_stock).then_some(ProductionOverview {
            rows: &self.rows,
            running: self.limit,
            progress_ms: self.last.progress,
        })
    }

    // A different item request only needs the unchanged slots from the
    // machine. Reading it must not publish or allocate unrelated batches.
    pub(super) fn read_other(
        &self,
        id: usize,
        machine: &Machine,
        items: (ItemId, ItemId),
    ) -> ProductionRow {
        let mut row = self.rows[id];
        if items.0 != self.last.input.0 {
            row.input = machine.input.count(items.0);
        }
        if items.1 != self.last.output.0 {
            row.output = machine.output.count(items.1);
        }
        row
    }

    pub(super) fn snapshot(&self, items: (ItemId, ItemId)) -> Option<&[ProductionRow]> {
        (items == (self.last.input.0, self.last.output.0)).then_some(&self.rows)
    }

    pub(super) fn step(&mut self, d: Delta, pool: &impl PageExecutor, size: usize) {
        self.published.take();
        pool.for_each(&mut self.rows[..self.limit], size, |_, page| {
            if d.renewals == 0 {
                // Progress is shared. Without a renewal, only energy changes.
                for row in page {
                    row.energy_used += d.energy;
                }
            } else {
                for row in page {
                    row.step(d);
                }
            }
        });
        self.last = d;
    }

    // 只在需要旧机器对象时创建在制记录。若曾经发布过，则按绝对值同步；
    // 当前批次的预留不变，不能再次扣料，也不能给不存在的物品添加零槽。
    fn write(&self, id: usize, m: &mut Machine) {
        if id >= self.limit {
            m.last_wait = Wait::SourceShort;
            return;
        }
        m.last_wait = Wait::None;
        let row = &self.rows[id];
        let order = m.order.as_mut().expect("verified order");
        row.project(
            self.last,
            m.next_seq,
            order,
            &mut m.batches,
            &mut m.input,
            &mut m.output,
        );
        m.next_seq = row.next_seq;
        m.energy_used = row.energy_used;
        order.remaining = row.remaining_batches;
    }

    fn synced(&self, id: usize) -> bool {
        self.published
            .get()
            .is_some_and(|flags| flags[id / BLOCK].get().is_some())
    }

    pub(super) fn capture(&self, id: usize, machine: &Machine) -> MachineState {
        if self.synced(id) || id >= self.limit {
            return machine.capture();
        }
        let row = &self.rows[id];
        let mut input = machine.input.clone();
        let mut output = machine.output.clone();
        let mut batches = machine.batches.clone();
        row.project(
            self.last,
            machine.next_seq,
            machine.order.as_ref().expect("verified order"),
            &mut batches,
            &mut input,
            &mut output,
        );
        let mut state = machine.save_parts(&input, &output, batches.into_vec());
        state.next_seq = row.next_seq;
        state.energy_used = row.energy_used;
        state.order.as_mut().expect("verified order").remaining = row.remaining_batches;
        state
    }

    pub(super) fn publish(&self, id: usize, cells: &[Cell]) {
        let flags = self.published.get_or_init(|| {
            (0..self.rows.len().div_ceil(BLOCK))
                .map(|_| OnceLock::new())
                .collect()
        });
        let block = id / BLOCK;
        flags[block].get_or_init(|| {
            let start = block * BLOCK;
            for (i, cell) in cells[start..].iter().take(BLOCK).enumerate() {
                self.write(start + i, &mut write_lock(cell));
            }
        });
    }

    pub(super) fn flush(&self, start: usize, cells: &[Cell]) {
        for (offset, cell) in cells.iter().enumerate() {
            let i = start + offset;
            // 已发布块可能持有可写物流句柄，不再锁定或覆盖。
            if !self.synced(i) {
                self.write(i, &mut write_lock(cell));
            }
        }
    }

    pub(super) fn finish(&self, index: usize, m: &mut Machine) {
        if !self.synced(index) {
            self.write(index, m);
        }
    }
}
