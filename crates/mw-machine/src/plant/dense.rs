//! 只对已证明同相、连续获电的单槽机器紧凑存储数值。
//! 进度与物品编号归整个区间，配方、预留、端口仍归原机器。
use super::parallel::Cell;
use super::window::Delta;
use super::{write_lock, Machine};
use mw_power::{PageExecutor, Wait};
use std::sync::OnceLock;

const N: usize = 32;

// 每台 32 字节。一个区间内的变动字段总是一同读取和写回。
#[derive(Default)]
struct Row {
    energy: u64,
    next_seq: u64,
    remaining: u64,
    input: u32,
    output: u32,
}

#[repr(align(64))]
#[derive(Default)]
struct Block {
    rows: [Row; N],
    len: usize,
    published: OnceLock<()>,
}

impl Block {
    fn capture(&mut self, m: &Machine, d: Delta) {
        self.rows[self.len] = Row {
            energy: m.energy_used,
            next_seq: m.next_seq,
            remaining: m.remaining_batches(),
            input: m.input.count(d.input.0),
            output: m.output.count(d.output.0),
        };
        self.len += 1;
    }

    fn step(&mut self, d: Delta) {
        self.published.take();
        for row in &mut self.rows[..self.len] {
            row.energy += d.energy;
            row.next_seq += d.renewals;
            row.remaining -= d.renewals;
            row.input -= d.input.1;
            row.output += d.output.1;
        }
    }

    // 按绝对数回写，不重放。仅进度变化时不触碰空槽。
    fn write(&self, i: usize, m: &mut Machine, d: Delta) {
        let row = &self.rows[i];
        m.energy_used = row.energy;
        m.batches[0].progress_ms = d.progress;
        if m.next_seq != row.next_seq {
            m.next_seq = row.next_seq;
            m.batches[0].seq = m.next_seq - 1;
            m.order.as_mut().expect("verified order").remaining = row.remaining;
            let input = d.input.0;
            let output = d.output.0;
            m.input.extract(input, m.input.count(input) - row.input);
            m.output.insert(output, row.output - m.output.count(output));
        }
    }

    fn publish(&self, cells: &[Cell], d: Delta) {
        // 一块只回写一次，不在持有读卫时抢写锁。已发出的句柄可能
        // 修改该块，之后的全量同步同样必须跳过它。
        self.published.get_or_init(|| {
            for (i, cell) in cells[..self.len].iter().enumerate() {
                self.write(i, &mut write_lock(cell), d);
            }
        });
    }
}

pub(super) struct Dense {
    blocks: Vec<Block>,
    limit: usize,
    // 首次开工直接提交原机器。只有续批才会让原机器上的数值过期。
    pending: Option<Delta>,
}

impl Dense {
    pub(super) fn start(
        cells: &[Cell],
        limit: usize,
        d: Delta,
        pool: &impl PageExecutor,
        size: usize,
    ) -> Self {
        let mut blocks = pool.generate(cells.len().div_ceil(N), size.div_ceil(N), |b| {
            let start = b * N;
            let mut block = Block::default();
            for (offset, cell) in cells[start..].iter().take(N).enumerate() {
                let mut m = write_lock(cell);
                if start + offset >= limit {
                    m.last_wait = Wait::SourceShort;
                    continue;
                }
                m.last_wait = Wait::None;
                if m.batches.is_empty() {
                    m.start(1);
                }
                m.apply_step(d);
                block.capture(&m, d);
            }
            block
        });
        blocks.truncate(limit.div_ceil(N));
        Self {
            blocks,
            limit,
            pending: None,
        }
    }

    pub(super) fn step(&mut self, d: Delta, pool: &impl PageExecutor, size: usize) {
        pool.for_each(&mut self.blocks, size.div_ceil(N), |_, page| {
            for block in page {
                block.step(d);
            }
        });
        self.pending = Some(d);
    }

    pub(super) fn publish(&self, index: usize, cells: &[Cell]) {
        if let Some(d) = self.pending.filter(|_| index < self.limit) {
            let b = index / N;
            self.blocks[b].publish(&cells[b * N..], d);
        }
    }

    pub(super) fn flush(&self, cells: &[Cell]) {
        if let Some(d) = self.pending {
            for (block, chunk) in self.blocks.iter().zip(cells.chunks(N)) {
                block.publish(chunk, d);
            }
        }
    }

    pub(super) fn finish(&self, index: usize, m: &mut Machine) {
        if let Some(d) = self.pending {
            let block = &self.blocks[index / N];
            if block.published.get().is_none() {
                block.write(index % N, m, d);
            }
        }
    }
}
