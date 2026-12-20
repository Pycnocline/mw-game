//! 变更页可以在发布时预计算计数，也可以捕获时钟，等读者访问时再计算。
use super::{Arc, Cargo, Clock, Page, ProductionRow, Stock};
use crate::plant::delta::Model;

// 读取时沿用权威端的整数投影。每个快照只保留自有时钟列及两个不可变引用。
pub(in crate::plant) struct Snapshot {
    elapsed: u64,
    rows: Vec<Clock>,
    stock: Arc<Vec<Stock>>,
    cargo: Cargo,
}

impl Snapshot {
    pub(in crate::plant) fn len(&self) -> usize {
        self.rows.len()
    }

    #[inline]
    pub(in crate::plant) fn at(&self, i: usize, dt: u64) -> Option<ProductionRow> {
        let clock = self.rows.get(i)?;
        Some(Page::project(
            &self.stock[i],
            clock,
            self.elapsed + dt,
            self.cargo.at(i),
        ))
    }

    pub(in crate::plant) fn write(&self, dt: u64, rows: &mut [ProductionRow]) {
        let elapsed = self.elapsed + dt;
        for (i, ((s, c), out)) in self.stock.iter().zip(&self.rows).zip(rows).enumerate() {
            *out = Page::project(s, c, elapsed, self.cargo.at(i));
        }
    }
}

impl Page {
    pub(in crate::plant) fn snapshot(&self) -> Snapshot {
        Snapshot {
            elapsed: 0,
            rows: Vec::new(),
            stock: self.stock.clone(),
            cargo: self.cargo.clone(),
        }
    }

    pub(in crate::plant) fn capture_clocks(&self, elapsed: u64, out: &mut Snapshot) {
        out.elapsed = elapsed + self.pending;
        // 同一页号可能已属于新窗口，复用缓冲时要换掉旧基线。
        out.stock.clone_from(&self.stock);
        out.cargo.clone_from(&self.cargo);
        out.rows.clone_from(&self.rows);
    }

    pub(in crate::plant) fn capture_models(&self, elapsed: u64, out: &mut Vec<Model>) {
        let elapsed = elapsed + self.pending;
        out.clear();
        out.extend(
            self.stock
                .iter()
                .zip(&self.rows)
                .enumerate()
                .map(|(i, (s, c))| Model {
                    base: Self::project(s, c, elapsed, self.cargo.at(i)),
                    first: if elapsed < c.left {
                        c.left - elapsed
                    } else {
                        c.duration - (elapsed - c.left) % c.duration
                    },
                    duration: c.duration,
                    power: if c.on { s.power } else { 0 },
                    take: s.take,
                    give: s.give,
                }),
        );
    }
}
