//! 同一页整批开工且连续获电时，除序号和周期外只读一次公共列。
//! 授权分裂或手动进出货会撤销此证明，所有行仍保有独立状态。
use super::{Clock, ProductionRow, Stock};

pub(super) enum Periods {
    Uniform(u64),
    Mixed(Vec<u64>),
}

impl Periods {
    pub(super) fn collect(stock: &[Stock], clocks: &[Clock]) -> Option<Self> {
        let first = stock.first()?;
        if stock.iter().any(|s| {
            s.running
                || s.take != first.take
                || s.give != first.give
                || s.power != first.power
                || ProductionRow {
                    id: first.base.id,
                    ..s.base
                } != first.base
        }) {
            return None;
        }
        let duration = clocks[0].duration;
        Some(if clocks.iter().all(|c| c.duration == duration) {
            Self::Uniform(duration)
        } else {
            Self::Mixed(clocks.iter().map(|c| c.duration).collect())
        })
    }

    #[inline]
    pub(super) fn read(&self, s: &Stock, served: u64, rows: &mut [ProductionRow]) {
        let first = s.base.id;
        let mut base = s.base;
        base.energy_used += served * s.power;
        let project = |done: u64| {
            let mut row = base;
            row.next_seq += done + 1;
            row.remaining_batches -= done + 1;
            row.input -= ((done + 1) * u64::from(s.take)) as u32;
            row.output += (done * u64::from(s.give)) as u32;
            row
        };
        match self {
            Self::Uniform(period) => {
                let row = project(served / period);
                for (i, dst) in rows.iter_mut().enumerate() {
                    *dst = ProductionRow {
                        id: first + i,
                        ..row
                    };
                }
            }
            Self::Mixed(periods) => {
                for (i, (dst, period)) in rows.iter_mut().zip(periods).enumerate() {
                    *dst = ProductionRow {
                        id: first + i,
                        ..project(served / period)
                    };
                }
            }
        }
    }
}
