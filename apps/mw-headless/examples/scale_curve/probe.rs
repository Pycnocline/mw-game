//! 判定器自检用的合成负载：默认每刻线性遍历，`--degrade` 换成已知更慢的写法。
//! 不代表任何生产系统，只用来证明回归判定抓得住退化、且不误报原样重跑。

/// 每格的运算次数，让原样负载落在几十微秒，高于判定的绝对下限。
const WORK: usize = 100;

/// 注入的退化方式。
#[derive(Clone, Copy, PartialEq)]
pub enum Degrade {
    /// 原样，线性。
    None,
    /// 同样的结果，多做约三成工作。
    Slower,
    /// 同样的结果，每处理一格重扫一遍全表（平方）。
    Quadratic,
    /// 同样的结果，每刻多一次临时分配。
    Alloc,
    /// 同样的结果，每一百刻才多做一大份工作，摊到均值约五成。
    Rare,
    /// 同样的结果，每五十刻有一刻多做一倍，均值几乎不变，只有 P99 看得出。
    Spike,
}

/// 合成负载的状态。
pub struct Probe {
    cells: Vec<u64>,
    sum: u64,
    ticks: usize,
    degrade: Degrade,
}

fn mix(value: u64) -> u64 {
    std::hint::black_box(value)
        .wrapping_mul(0x9e37_79b9_7f4a_7c15)
        .rotate_left(17)
}

impl Probe {
    /// 由固定种子生成 `n` 格初值。
    pub fn build(n: usize, degrade: Degrade) -> Self {
        let mut state = super::tick::SEED;
        let cells = (0..n)
            .map(|_| {
                state = mix(state).wrapping_add(1);
                state
            })
            .collect();
        Self {
            cells,
            sum: 0,
            ticks: 0,
            degrade,
        }
    }

    /// 每格做固定的 `WORK` 次运算，逐格累加。
    fn total(cells: &[u64]) -> u64 {
        cells.iter().fold(0, |sum, &cell| {
            sum.wrapping_add((0..WORK).fold(cell, |value, _| mix(value)))
        })
    }

    /// 推进一刻。各退化方式的结果与原样完全相同，只有代价不同。
    pub fn step(&mut self) {
        let cells = &self.cells;
        let total = match self.degrade {
            Degrade::None => Self::total(cells),
            Degrade::Slower => {
                std::hint::black_box(Self::total(&cells[..cells.len() * 3 / 10]));
                Self::total(cells)
            }
            Degrade::Quadratic => {
                for i in 0..cells.len() {
                    // 每处理一格都重扫全表，结果丢弃。
                    std::hint::black_box(cells.iter().fold(i as u64, |a, &c| a ^ mix(c)));
                }
                Self::total(cells)
            }
            Degrade::Rare | Degrade::Spike => {
                let (every, extra) = match self.degrade {
                    Degrade::Rare => (100, 50),
                    _ => (50, 1),
                };
                if self.ticks % every == 0 {
                    for _ in 0..extra {
                        std::hint::black_box(Self::total(cells));
                    }
                }
                Self::total(cells)
            }
            Degrade::Alloc => Self::total(&std::hint::black_box(cells.clone())),
        };
        self.sum = self.sum.wrapping_add(total);
        self.ticks += 1;
    }

    /// 末状态摘要。
    pub fn digest(&self) -> u64 {
        self.sum
    }
}
