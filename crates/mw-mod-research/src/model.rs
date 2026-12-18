//! 研究系统只读视图与事件定义。

use mw_research::Pause;

/// 单个研究节点完成后向同刻后续阶段发出的解锁事件。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResearchUnlocked {
    /// 完成的研究节点标识。
    pub research_id: String,
    /// 本研究解锁的配方或内容列表。
    pub unlocks: Vec<String>,
}

/// 单个研究台上正在推进的研究任务只读视图。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JobView {
    /// 研究台编号。
    pub bench: u32,
    /// 当前研究节点标识。
    pub research: String,
    /// 当前累计千分算力进度。
    pub progress_milli: u64,
    /// 当前研究台是否检测到样品就绪。
    pub sample_present: bool,
}

/// 研究解锁系统可跨线程读取的只读快照。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ResearchSnapshot {
    /// 当前推进到的游戏毫秒。
    pub now_ms: u64,
    /// 当前向研究台分配的每秒算力。
    pub compute_per_s: u64,
    /// 当前实验室供能等级（`0..=7`）。
    pub power_tier: u8,
    /// 已完成研究节点总数。
    pub done_count: usize,
    /// 已完成研究节点标识列表，按字母序。
    pub done: Vec<String>,
    /// 已解锁配方列表，按字母序。
    pub unlocked_recipes: Vec<String>,
    /// 当前进行中的研究台任务列表，按研究台编号升序。
    pub active_jobs: Vec<JobView>,
    /// 最近一次推进中因欠算力或缺样品等暂停的研究台状态。
    pub last_pauses: Vec<(u32, Pause)>,
    /// 实验室内剩余研究样品库存。
    pub materials: Vec<(String, u32)>,
}
