//! 同一页整批开工且连续获电时，除序号和周期外只读一次公共列。
//! 授权分裂或手动进出货会撤销此证明，所有行仍保有独立状态。
use super::{Clock, ProductionRow, Stock};

const MAX_PERIODS: usize = 8;

pub(super) enum Periods {
    Uniform(u64),
    Few(Vec<u64>, Vec<u8>),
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
            let mut unique = Vec::with_capacity(MAX_PERIODS);
            let mut codes = Vec::with_capacity(clocks.len());
            for clock in clocks {
                let code = unique.iter().position(|&v| v == clock.duration);
                if code.is_none() && unique.len() == MAX_PERIODS {
                    return Some(Self::Mixed(clocks.iter().map(|c| c.duration).collect()));
                }
                codes.push(code.unwrap_or_else(|| {
                    unique.push(clock.duration);
                    unique.len() - 1
                }) as u8);
            }
            Self::Few(unique, codes)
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
            Self::Few(periods, codes) => {
                // 仅在基线、功率、配方计数及供电时间有一致性证明的页中复用。
                let mut table = [base; MAX_PERIODS];
                for (slot, &period) in table.iter_mut().zip(periods) {
                    *slot = project(served / period);
                }
                for (i, (dst, &code)) in rows.iter_mut().zip(codes).enumerate() {
                    *dst = ProductionRow {
                        id: first + i,
                        ..table[usize::from(code)]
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

#[test]
fn period_table_matches_individual_clocks_through_the_fallback_boundary() {
    let base = ProductionRow {
        id: 256,
        energy_used: 77,
        next_seq: 42,
        remaining_batches: 100,
        input: 500,
        output: 12,
    };
    for distinct in [1, 2, 5, MAX_PERIODS, MAX_PERIODS + 1] {
        let mut stock = Vec::new();
        let mut clocks = Vec::new();
        for i in 0..37 {
            let duration = 10 + ((i * 7) % distinct) as u64;
            stock.push(Stock {
                base: ProductionRow {
                    id: base.id + i,
                    ..base
                },
                first: duration,
                running: false,
                items: (1, 2),
                take: 3,
                give: 2,
                power: 10,
            });
            clocks.push(Clock {
                served: 0,
                left: duration,
                duration,
                on: true,
                running: true,
            });
        }
        let periods = Periods::collect(&stock, &clocks).unwrap();
        assert_eq!(
            matches!(periods, Periods::Few(..)),
            (2..=MAX_PERIODS).contains(&distinct)
        );
        let mut rows = vec![base; stock.len()];
        for elapsed in [0, 9, 10, 11, 143, 360] {
            periods.read(&stock[0], elapsed, &mut rows);
            for (i, row) in rows.iter().enumerate() {
                assert_eq!(
                    *row,
                    super::Page::project(&stock[i], &clocks[i], elapsed, [0, 0])
                );
            }
        }
        stock[3].base.input -= 1;
        assert!(Periods::collect(&stock, &clocks).is_none());
    }
}
