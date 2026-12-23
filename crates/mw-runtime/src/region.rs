//! 区域子树：把世界按水平区块分成固定大小的区域，每个区域由一个并行任务独占推进。
//! 本模块只含纯数据划分与受控并行原语，不依赖任何玩法模块。设计见
//! `docs/design/simulation/region-workers.md`。

mod overlap;
mod pages;
use crate::{BlockPos, ChunkPos};
use mw_coord::Coord;
use rayon::prelude::*;
use std::collections::BTreeMap;
use std::sync::Arc;

/// 区域编号，水平两轴，按 x、z 排序。同一竖直柱内的所有高度属于同一区域。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RegionId {
    /// 水平坐标，单位为区域。
    pub x: Coord,
    /// 纵深坐标，单位为区域。
    pub z: Coord,
}

/// 区域划分：每个区域边长为 `1 << shift` 个区块。划分只取决于坐标，与线程数无关，
/// 因此换线程数不会改变结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RegionGrid {
    shift: u32,
}

impl RegionGrid {
    /// 默认边长 4 个区块（64 个方块）。
    pub const DEFAULT_SHIFT: u32 = 2;

    /// 建立划分。`shift` 超过 8（边长 256 区块）视为无意义，截断到 8。
    pub const fn new(shift: u32) -> Self {
        Self {
            shift: if shift > 8 { 8 } else { shift },
        }
    }

    /// 区域边长以区块计的 2 的幂次。
    pub const fn shift(self) -> u32 {
        self.shift
    }

    /// 区块所在区域，负坐标向下取整。
    pub const fn of_chunk(self, c: ChunkPos) -> RegionId {
        RegionId {
            x: c.x >> self.shift,
            z: c.z >> self.shift,
        }
    }

    /// 方块所在区域。
    pub const fn of_block(self, p: BlockPos) -> RegionId {
        self.of_chunk(p.chunk())
    }

    /// 与另一区域是否八邻接（含自身返回 false）。
    pub fn adjacent(a: RegionId, b: RegionId) -> bool {
        a != b && (a.x - b.x).abs() <= 1 && (a.z - b.z).abs() <= 1
    }
}

impl Default for RegionGrid {
    fn default() -> Self {
        Self::new(Self::DEFAULT_SHIFT)
    }
}

/// 受控并行原语。没有线程池时依稳定顺序串行执行，结果必须与并行完全一致。
#[derive(Clone, Copy)]
pub struct Par<'a> {
    pub(crate) pool: Option<&'a rayon::ThreadPool>,
}

impl<'a> Par<'a> {
    /// 只用调用线程。
    pub const fn serial() -> Self {
        Self { pool: None }
    }

    /// 使用宿主的线程池。
    pub const fn with_pool(pool: &'a rayon::ThreadPool) -> Self {
        Self { pool: Some(pool) }
    }

    /// 并行处理每一项。各项之间不得共享可变状态；输出的顺序由调用方按项目顺序收集。
    pub fn each<T: Send>(self, items: &mut [T], f: impl Fn(&mut T) + Sync + Send) {
        match self.pool {
            Some(pool) if items.len() > 1 => {
                pool.install(|| items.par_iter_mut().for_each(f));
            }
            _ => items.iter_mut().for_each(f),
        }
    }
}

/// 一个区域内的世界分片。两阶段更新：先各自计算并产出发往他区的消息，
/// 再按固定顺序交付消息，最后各自应用。
pub trait Shard: Send {
    /// 跨区消息，例如越界的流体量、物品或电流。
    type Msg: Send;
    /// 阶段一：只读写本区状态，把越过边界的部分以 `(目标区域, 消息)` 写入 `out`。
    fn compute(&mut self, now_ms: u64, out: &mut Vec<(RegionId, Self::Msg)>);
    /// 阶段二：按 (来源区域, 来源内顺序) 升序收到本区的全部消息并应用。
    fn apply(&mut self, now_ms: u64, inbox: Vec<Self::Msg>);
}

type Outbox<S> = Vec<(RegionId, <S as Shard>::Msg)>;

/// 推进一轮两阶段更新。消息顺序只取决于区域编号与区域内产出顺序，与线程调度无关。
/// 发往不存在区域的消息被丢弃并计数返回，由调用方决定是否创建区域。
pub fn step_shards<S: Shard>(
    shards: &mut BTreeMap<RegionId, S>,
    now_ms: u64,
    par: Par<'_>,
) -> usize {
    let mut work: Vec<(RegionId, &mut S, Outbox<S>)> = shards
        .iter_mut()
        .map(|(&id, s)| (id, s, Vec::new()))
        .collect();
    par.each(&mut work, |(_, s, out)| s.compute(now_ms, out));

    // 按来源区域升序汇总，天然得到确定的交付顺序。
    let mut inboxes: BTreeMap<RegionId, Vec<S::Msg>> = BTreeMap::new();
    for (_, _, out) in &mut work {
        for (to, msg) in out.drain(..) {
            inboxes.entry(to).or_default().push(msg);
        }
    }
    let mut dropped = 0;
    let mut applying: Vec<(&mut S, Vec<S::Msg>)> = Vec::new();
    let mut by_id: BTreeMap<RegionId, &mut S> =
        work.into_iter().map(|(id, s, _)| (id, s)).collect();
    for (to, msgs) in inboxes {
        match by_id.remove(&to) {
            Some(s) => applying.push((s, msgs)),
            None => dropped += msgs.len(),
        }
    }
    // 没有收到消息的区域也要进入阶段二，保证每轮每区恰好应用一次。
    for (_, s) in by_id {
        applying.push((s, Vec::new()));
    }
    let mut slots: Vec<_> = applying.into_iter().map(Some).collect();
    par.each(&mut slots, |slot| {
        if let Some((s, msgs)) = slot.take() {
            s.apply(now_ms, msgs);
        }
    });
    dropped
}

/// 各类工作的线程预算，单位为线程数。总和不超过检测到的并行度；核心极少时各类至少 1 个，允许略微超订。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThreadBudget {
    /// 世界模拟（区域 worker）线程数。
    pub sim: usize,
    /// 区块生成、光照与网格的工作线程数。
    pub chunks: usize,
    /// 留给主线程与渲染、存档与网络 IO 的线程数。
    pub reserved: usize,
}

impl ThreadBudget {
    /// 默认分配：先留 2 个线程给主线程与 IO（核心不足 4 个时只留 1 个），
    /// 其余约四分之一给模拟、其余给区块。模拟线程没有固定上限，
    /// 只受剩余核心数约束。结果只影响速度，不影响游戏结果。
    pub fn auto(available: usize) -> Self {
        let n = available.max(1);
        let reserved = if n >= 4 { 2 } else { 1 };
        let rest = n.saturating_sub(reserved).max(1);
        let sim = (rest / 4).max(1);
        let chunks = rest.saturating_sub(sim).max(1);
        Self {
            sim,
            chunks,
            reserved,
        }
    }
}

/// 线程预算的选择方式，由设置界面或启动参数给出。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ThreadMode {
    /// 按检测到的并行度用 [ThreadBudget::auto] 分配。
    #[default]
    Auto,
    /// 玩家指定模拟与区块各用多少线程。0 按 1 处理，不检查是否超过核心数。
    Manual {
        /// 模拟线程数。
        sim: usize,
        /// 区块线程数。
        chunks: usize,
    },
}

impl ThreadMode {
    /// 换算为具体预算。手动模式保留 `reserved` 的自动值，仅作显示。
    pub fn resolve(self, available: usize) -> ThreadBudget {
        let auto = ThreadBudget::auto(available);
        match self {
            Self::Auto => auto,
            Self::Manual { sim, chunks } => ThreadBudget {
                sim: sim.max(1),
                chunks: chunks.max(1),
                reserved: auto.reserved,
            },
        }
    }
}

/// 模拟专用共享线程池句柄。对外隐藏 `rayon`，宿主无需直接依赖 `rayon`。
#[derive(Clone)]
pub struct SimPool(Arc<rayon::ThreadPool>);

impl SimPool {
    /// 创建包含 `threads` 个工作线程的模拟线程池（至少 1 个）。
    pub fn new(threads: usize) -> Result<Self, String> {
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads.max(1))
            .thread_name(|i| format!("mw-sim-{i}"))
            .build()
            .map(|p| Self(Arc::new(p)))
            .map_err(|e| e.to_string())
    }

    /// 按线程预算中的 `sim` 创建模拟线程池。
    pub fn for_budget(budget: ThreadBudget) -> Result<Self, String> {
        Self::new(budget.sim)
    }

    /// 线程池内的工作线程数。
    pub fn threads(&self) -> usize {
        self.0.current_num_threads()
    }

    /// 以受控并行原语借用此线程池。
    pub fn par(&self) -> Par<'_> {
        Par::with_pool(&self.0)
    }

    pub(crate) fn inner(&self) -> Arc<rayon::ThreadPool> {
        Arc::clone(&self.0)
    }
}

impl std::fmt::Debug for SimPool {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SimPool")
            .field("threads", &self.threads())
            .finish()
    }
}

/// 宿主为一局游戏持有的线程预算与模拟池。克隆只共享工作线程，不复制世界状态。
/// 区块流按 `budget().chunks` 另分配生成、光照和网格工作线程。
#[derive(Clone, Debug)]
pub struct WorldWorkers {
    budget: ThreadBudget,
    pool: Option<SimPool>,
}

impl WorldWorkers {
    /// 只在选定存档中的真实配置后调用。稳定世界和单线程测试世界直接在调用线程运行。
    pub fn new(
        profile: &crate::profile::WorldProfile,
        mut budget: ThreadBudget,
    ) -> Result<Self, String> {
        budget.chunks = budget.chunks.max(1);
        budget.reserved = budget.reserved.max(1);
        budget.sim = if profile.sim.sharded() {
            budget.sim.max(1)
        } else {
            1
        };
        let pool = (budget.sim > 1)
            .then(|| SimPool::for_budget(budget))
            .transpose()?;
        if let Some(pool) = &pool {
            budget.sim = pool.threads();
        }
        Ok(Self { budget, pool })
    }

    /// 本局的有效预算，不写入存档。
    pub fn budget(&self) -> ThreadBudget {
        self.budget
    }

    /// 供独立世界的装配入口复用同一模拟池。
    pub fn pool(&self) -> Option<&SimPool> {
        self.pool.as_ref()
    }

    /// 供确定性切片任务复用同一模拟池。没有池时保持串行。
    pub fn par(&self) -> Par<'_> {
        self.pool().map_or_else(Par::serial, SimPool::par)
    }
}
