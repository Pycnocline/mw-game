//! 创造模式的多方块一键搭建：按搭建清单把缺的格子分帧铺上。
//!
//! 队列在 `mw-construct`，这里只接本地世界。清单里能右键使用和不可破坏的方块不覆盖；
//! 没载入的格子留着，走近后继续。没放完的队列随维度存档，见 `works`。

use crate::game::VoxelGame;
use mw_construct::{BuildPlan, JobId, Queue, Site, Supply};
use mw_world::{BlockId, BlockPos, BlockRegistry, AIR, UNBREAKABLE};

/// 一帧最多处理的格数。
const PER_FRAME: usize = 400;

/// 进行中的一键搭建。
pub(crate) struct Mega {
    queue: Queue,
    job: JobId,
}

impl Mega {
    pub(crate) fn encode(&self, registry: &dyn BlockRegistry) -> Vec<u8> {
        mw_construct::encode(&self.queue, registry)
    }

    pub(crate) fn decode(data: &[u8], registry: &dyn BlockRegistry) -> Option<Self> {
        let queue = mw_construct::decode(data, registry).ok()?;
        let job = queue.jobs().next()?;
        Some(Self { queue, job })
    }
}

/// 一键搭建要提示玩家的事。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MegaNotice {
    /// 全部放完。
    Finished,
}

struct Local<'a>(&'a mut VoxelGame);

impl Site for Local<'_> {
    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        self.0.block(pos)
    }

    fn replaceable(&self, id: BlockId) -> bool {
        id == AIR
            || self
                .0
                .registry
                .def(id)
                .is_some_and(|d| !d.usable && d.break_ms != UNBREAKABLE)
    }

    fn place(&mut self, cells: &[(BlockPos, BlockId)]) {
        for &(pos, id) in cells {
            if self.0.set_block(pos, id).is_some() {
                self.0.dim.streamer.mark_interactive(pos);
            }
        }
    }
}

struct Unlimited;

impl Supply for Unlimited {
    fn take(&mut self, _: BlockId, want: u32) -> u32 {
        want
    }
}

impl VoxelGame {
    /// 把 `controller` 处未成形结构缺的格子排进队列，返回格数。同时只搭一座，新的顶掉旧的。
    pub fn megabuild_start(&mut self, controller: BlockPos) -> usize {
        let Some(cells) = self.structure_plan(controller) else {
            return 0;
        };
        let plan = BuildPlan::new(
            cells
                .iter()
                .filter(|c| !c.ok)
                .filter_map(|c| Some((c.pos, *c.expected.first()?))),
        );
        let count = plan.cells().len();
        let mut queue = Queue::default();
        self.dim.works.mega = queue.push(plan).map(|job| Mega { queue, job });
        count
    }

    /// 还没放的格数。
    pub fn megabuild_remaining(&self) -> usize {
        self.dim.works.mega.as_ref().map_or(0, |m| {
            m.queue
                .status(m.job)
                .map_or(0, |s| s.total.saturating_sub(s.done))
        })
    }

    /// 每帧铺一批。
    pub fn megabuild_tick(&mut self) -> Option<MegaNotice> {
        let mut mega = self.dim.works.mega.take()?;
        mega.queue
            .advance(mega.job, &mut Local(self), &mut Unlimited, PER_FRAME);
        if mega.queue.status(mega.job).is_none() {
            return Some(MegaNotice::Finished);
        }
        self.dim.works.mega = Some(mega);
        None
    }
}
