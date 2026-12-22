use crate::queue::{Batch, Report, Site, Supply};
use mw_world::{BlockId, BlockPos, AIR};
use std::collections::{BTreeMap, VecDeque};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Job {
    pub(crate) paused: bool,
    pub(crate) total: usize,
    pub(crate) pending: VecDeque<(BlockPos, BlockId)>,
    pub(crate) batches: Vec<Batch>,
    pub(crate) remaining: BTreeMap<BlockId, u32>,
}

impl Job {
    pub(crate) fn new(total: usize, cells: VecDeque<(BlockPos, BlockId)>) -> Self {
        let mut remaining = BTreeMap::new();
        for (_, id) in &cells {
            *remaining.entry(*id).or_insert(0) += 1;
        }
        Job {
            paused: false,
            total,
            pending: cells,
            batches: Vec::new(),
            remaining,
        }
    }

    fn drop_need(&mut self, id: BlockId) {
        if let Some(n) = self.remaining.get_mut(&id) {
            *n -= 1;
            if *n == 0 {
                self.remaining.remove(&id);
            }
        }
    }

    fn defer(&mut self, cell: (BlockPos, BlockId)) {
        self.pending.push_back(cell);
    }

    /// 从队首看最多 `budget` 格，返回可以放且已扣到料的格子，其余放回队尾。
    pub(crate) fn pick(
        &mut self,
        site: &dyn Site,
        supply: &mut dyn Supply,
        budget: usize,
        limit: usize,
        report: &mut Report,
    ) -> Vec<(BlockPos, BlockId)> {
        let mut ready = Vec::new();
        let mut wanted: BTreeMap<BlockId, u32> = BTreeMap::new();
        for _ in 0..budget.min(self.pending.len()) {
            if ready.len() >= limit {
                break;
            }
            let Some(cell) = self.pending.pop_front() else {
                break;
            };
            match site.block(cell.0) {
                None => {
                    report.unloaded += 1;
                    self.defer(cell);
                }
                Some(now) if now == cell.1 => {
                    report.placed += 1;
                    self.drop_need(cell.1);
                }
                Some(now) if !site.replaceable(now) => {
                    report.blocked += 1;
                    self.defer(cell);
                }
                Some(_) => {
                    *wanted.entry(cell.1).or_insert(0) += 1;
                    ready.push(cell);
                }
            }
        }
        let mut got: BTreeMap<BlockId, u32> = wanted
            .iter()
            .map(|(&id, &want)| {
                // 挖空不用料。
                let got = if id == AIR {
                    want
                } else {
                    supply.take(id, want).min(want)
                };
                (id, got)
            })
            .collect();
        ready.retain(|&cell| match got.get_mut(&cell.1) {
            Some(n) if *n > 0 => {
                *n -= 1;
                self.drop_need(cell.1);
                true
            }
            _ => {
                *report.missing.entry(cell.1).or_insert(0) += 1;
                self.defer(cell);
                false
            }
        });
        ready
    }

    pub(crate) fn put_back(&mut self, cells: impl IntoIterator<Item = (BlockPos, BlockId)>) {
        for cell in cells {
            *self.remaining.entry(cell.1).or_insert(0) += 1;
            self.pending.push_back(cell);
        }
    }
}

pub(crate) fn count(cells: &[(BlockPos, BlockId)]) -> BTreeMap<BlockId, u32> {
    let mut out = BTreeMap::new();
    for (_, id) in cells {
        *out.entry(*id).or_insert(0) += 1;
    }
    out
}
