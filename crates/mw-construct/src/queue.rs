use crate::job::{count, Job};
use crate::plan::BuildPlan;
use mw_world::{BlockId, BlockPos};
use std::collections::BTreeMap;

/// 宿主的世界读写。
pub trait Site {
    /// 现在的方块；区块没载入返回 `None`。
    fn block(&self, pos: BlockPos) -> Option<BlockId>;
    /// 这个方块能否被直接盖掉（空气、流体、花草等）。
    fn replaceable(&self, id: BlockId) -> bool;
    /// 成批写入。传入的格子都已载入且可盖掉，宿主必须全部写入。
    fn place(&mut self, cells: &[(BlockPos, BlockId)]);
}

/// 材料来源。
pub trait Supply {
    /// 扣走最多 `want` 个，返回实际扣到的数量。
    fn take(&mut self, block: BlockId, want: u32) -> u32;
}

/// 一个建造任务的编号。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct JobId(pub u64);

/// 单位领走的一批格子，材料已经扣出。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Batch {
    /// 批次编号，在队列内唯一。
    pub id: u64,
    /// 要放的格子。
    pub cells: Vec<(BlockPos, BlockId)>,
}

/// 一次推进的结果。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// 本次完成的格数（含本来就放对的）。
    pub placed: usize,
    /// 因区块没载入而推后的格数。
    pub unloaded: usize,
    /// 被别的方块占住而推后的格数。
    pub blocked: usize,
    /// 因缺料而推后的方块与数量。
    pub missing: BTreeMap<BlockId, u32>,
}

/// 任务进度。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    /// 已完成格数。
    pub done: usize,
    /// 总格数。
    pub total: usize,
    /// 单位领走还没放下的格数。
    pub claimed: usize,
    /// 是否已暂停。
    pub paused: bool,
    /// 还没领走的格子需要的材料。
    pub remaining: BTreeMap<BlockId, u32>,
}

/// 全部建造任务。做完的任务自动移除。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Queue {
    pub(crate) jobs: BTreeMap<JobId, Job>,
    pub(crate) next: u64,
}

impl Queue {
    /// 排入一个计划。空计划返回 `None`。
    pub fn push(&mut self, plan: BuildPlan) -> Option<JobId> {
        if plan.cells.is_empty() {
            return None;
        }
        self.next += 1;
        let id = JobId(self.next);
        let total = plan.cells.len();
        self.jobs.insert(id, Job::new(total, plan.cells.into()));
        Some(id)
    }

    /// 还没做完的任务。
    pub fn jobs(&self) -> impl Iterator<Item = JobId> + '_ {
        self.jobs.keys().copied()
    }

    /// 还没放下的格子位置（已领走的在前），用来决定哪些区块要留着。
    pub fn upcoming(&self, job: JobId) -> impl Iterator<Item = BlockPos> + '_ {
        self.jobs.get(&job).into_iter().flat_map(|j| {
            let claimed = j.batches.iter().flat_map(|b| b.cells.iter());
            claimed.chain(j.pending.iter()).map(|c| c.0)
        })
    }

    /// 任务进度；做完或取消后返回 `None`。
    pub fn status(&self, job: JobId) -> Option<Status> {
        let j = self.jobs.get(&job)?;
        let claimed = j.batches.iter().map(|b| b.cells.len()).sum();
        Some(Status {
            done: j.total - j.pending.len() - claimed,
            total: j.total,
            claimed,
            paused: j.paused,
            remaining: j.remaining.clone(),
        })
    }

    /// 已领走还没放下的批次。
    pub fn batches(&self, job: JobId) -> &[Batch] {
        self.jobs.get(&job).map_or(&[], |j| &j.batches)
    }

    /// 暂停或续建。暂停时不直接铺放、不发新批次；已领走的批次仍可完成。
    pub fn set_paused(&mut self, job: JobId, paused: bool) {
        if let Some(j) = self.jobs.get_mut(&job) {
            j.paused = paused;
        }
    }

    /// 取消任务，返回已领未放、应退还的材料。已放的方块保留。
    pub fn cancel(&mut self, job: JobId) -> BTreeMap<BlockId, u32> {
        let Some(j) = self.jobs.remove(&job) else {
            return BTreeMap::new();
        };
        let held: Vec<_> = j.batches.into_iter().flat_map(|b| b.cells).collect();
        count(&held)
    }

    /// 直接铺放，最多看 `budget` 格。
    pub fn advance(
        &mut self,
        job: JobId,
        site: &mut dyn Site,
        supply: &mut dyn Supply,
        budget: usize,
    ) -> Report {
        let mut report = Report::default();
        let Some(j) = self.jobs.get_mut(&job).filter(|j| !j.paused) else {
            return report;
        };
        let ready = j.pick(site, supply, budget, budget, &mut report);
        report.placed += ready.len();
        if !ready.is_empty() {
            site.place(&ready);
        }
        self.drop_finished(job);
        report
    }

    /// 单位领一批：最多看 `budget` 格，领走最多 `limit` 格并扣料。
    pub fn claim(
        &mut self,
        job: JobId,
        site: &dyn Site,
        supply: &mut dyn Supply,
        budget: usize,
        limit: usize,
    ) -> (Option<Batch>, Report) {
        let mut report = Report::default();
        let Some(j) = self.jobs.get_mut(&job).filter(|j| !j.paused) else {
            return (None, report);
        };
        let cells = j.pick(site, supply, budget, limit, &mut report);
        if cells.is_empty() {
            self.drop_finished(job);
            return (None, report);
        }
        self.next += 1;
        let batch = Batch {
            id: self.next,
            cells,
        };
        j.batches.push(batch.clone());
        (Some(batch), report)
    }

    /// 单位到场放置。放不下的格子回到队列，返回应退还的材料。
    pub fn finish(
        &mut self,
        job: JobId,
        batch: u64,
        site: &mut dyn Site,
    ) -> BTreeMap<BlockId, u32> {
        let Some(j) = self.jobs.get_mut(&job) else {
            return BTreeMap::new();
        };
        let Some(at) = j.batches.iter().position(|b| b.id == batch) else {
            return BTreeMap::new();
        };
        let (mut ready, mut spare, mut failed) = (Vec::new(), Vec::new(), Vec::new());
        for cell in j.batches.swap_remove(at).cells {
            match site.block(cell.0) {
                Some(now) if now == cell.1 => spare.push(cell),
                Some(now) if site.replaceable(now) => ready.push(cell),
                _ => failed.push(cell),
            }
        }
        if !ready.is_empty() {
            site.place(&ready);
        }
        spare.extend_from_slice(&failed);
        j.put_back(failed);
        self.drop_finished(job);
        count(&spare)
    }

    /// 单位放弃一批：格子回到队列，返回应退还的材料。
    pub fn release(&mut self, job: JobId, batch: u64) -> BTreeMap<BlockId, u32> {
        let Some(j) = self.jobs.get_mut(&job) else {
            return BTreeMap::new();
        };
        let Some(at) = j.batches.iter().position(|b| b.id == batch) else {
            return BTreeMap::new();
        };
        let cells = j.batches.swap_remove(at).cells;
        let refund = count(&cells);
        j.put_back(cells);
        refund
    }

    fn drop_finished(&mut self, job: JobId) {
        let done = self.jobs.get(&job);
        if done.is_some_and(|j| j.pending.is_empty() && j.batches.is_empty()) {
            self.jobs.remove(&job);
        }
    }
}
