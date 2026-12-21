//! 任务引导后期组：击败、挖掘、液体提交、驯服、交互、自报六种任务目标，
//! 可选任务与前置关系、任选一与配方解锁奖励、队伍共享、提交台与观察台、一键领取与进度恢复。
//!
//! 全部为整数运算，只依赖事件与账本，不读墙钟；同样输入得到同样结果。
//! 本组的任务账本 [`TaskBoard`] 独立于既有 [`crate::Book`]，不改它的存档编码。

mod prereq;
mod reward;
mod station;

pub use prereq::*;
pub use reward::*;
pub use station::*;

use crate::DataError;
use std::collections::{BTreeMap, BTreeSet};

/// 后期六种任务类型，键名即 `base:quest_task_<键名>` 的后缀。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskKind {
    /// 击败指定生物若干只。
    Hunt,
    /// 挖掘指定方块若干块。
    Break,
    /// 向提交台提交液体。
    Fluid,
    /// 驯服指定生物。
    Tame,
    /// 对指定物品或生物使用一次。
    Interact,
    /// 需玩家点击确认的自报任务。
    Checkbox,
}

impl TaskKind {
    /// 全部类型。
    pub const ALL: [TaskKind; 6] = [
        TaskKind::Hunt,
        TaskKind::Break,
        TaskKind::Fluid,
        TaskKind::Tame,
        TaskKind::Interact,
        TaskKind::Checkbox,
    ];

    /// 数据里的键名。
    pub fn key(self) -> &'static str {
        match self {
            TaskKind::Hunt => "hunt",
            TaskKind::Break => "break",
            TaskKind::Fluid => "fluid",
            TaskKind::Tame => "tame",
            TaskKind::Interact => "interact",
            TaskKind::Checkbox => "checkbox",
        }
    }

    /// 按键名解析；六种之外返回 `None`。
    pub fn parse(key: &str) -> Option<TaskKind> {
        TaskKind::ALL.into_iter().find(|k| k.key() == key)
    }
}

/// 任务目标：每种类型带上要观察的对象与数量。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaterGoal {
    /// 击败 `qty` 只指定生物。
    Hunt { mob: String, qty: u32 },
    /// 挖掘 `qty` 块指定方块。
    Break { block: String, qty: u32 },
    /// 提交 `amount` 单位指定液体。
    Fluid { fluid: String, amount: u32 },
    /// 驯服 1 只指定生物。
    Tame { mob: String },
    /// 对指定物品或生物使用一次。
    Interact { target: String },
    /// 玩家点击确认。
    Checkbox,
}

impl LaterGoal {
    /// 目标属于哪种类型。
    pub fn kind(&self) -> TaskKind {
        match self {
            LaterGoal::Hunt { .. } => TaskKind::Hunt,
            LaterGoal::Break { .. } => TaskKind::Break,
            LaterGoal::Fluid { .. } => TaskKind::Fluid,
            LaterGoal::Tame { .. } => TaskKind::Tame,
            LaterGoal::Interact { .. } => TaskKind::Interact,
            LaterGoal::Checkbox => TaskKind::Checkbox,
        }
    }

    /// 完成所需的总量；零量目标视为不可完成，返回 0。
    pub fn target(&self) -> u32 {
        match self {
            LaterGoal::Hunt { qty, .. } | LaterGoal::Break { qty, .. } => *qty,
            LaterGoal::Fluid { amount, .. } => *amount,
            _ => 1,
        }
    }

    fn observe(&self, ev: &LaterEvent) -> u32 {
        match (self, ev) {
            (LaterGoal::Hunt { mob, .. }, LaterEvent::Killed(m))
            | (LaterGoal::Tame { mob }, LaterEvent::Tamed(m))
                if mob == m =>
            {
                1
            }
            (LaterGoal::Break { block, .. }, LaterEvent::Broke(b)) if block == b => 1,
            (LaterGoal::Fluid { fluid, .. }, LaterEvent::FluidSubmitted { fluid: f, amount })
                if fluid == f =>
            {
                *amount
            }
            (LaterGoal::Interact { target }, LaterEvent::Used(t)) if target == t => 1,
            (LaterGoal::Checkbox, LaterEvent::Confirmed) => 1,
            _ => 0,
        }
    }
}

/// 驱动任务进度的游戏事件。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaterEvent {
    /// 击败了某种生物。
    Killed(String),
    /// 挖掘了某种方块。
    Broke(String),
    /// 向提交台提交了液体。
    FluidSubmitted {
        /// 液体标识。
        fluid: String,
        /// 本次接收的量。
        amount: u32,
    },
    /// 驯服了某种生物。
    Tamed(String),
    /// 对某个物品或生物使用了一次。
    Used(String),
    /// 玩家点击了确认。
    Confirmed,
}

/// 一条后期任务。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaterTask {
    /// 任务标识。
    pub id: String,
    /// 目标。
    pub goal: LaterGoal,
    /// 可选任务不拦后续任务，只给额外奖励。
    pub optional: bool,
    /// 前置关系；`None` 表示无前置。
    pub prereq: Option<Prereq>,
    /// 奖励。
    pub reward: LaterReward,
    /// 队伍共享方式。
    pub share: ShareMode,
}

/// 任务账本：进度、完成与领取，事件按编号只处理一次。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct TaskBoard {
    pub(crate) done: BTreeMap<String, u64>,
    pub(crate) progress: BTreeMap<String, u32>,
    pub(crate) claimed: BTreeSet<(String, u64)>,
    seen: BTreeSet<u64>,
}

/// 任务账本的可存档内容：完成者、进度、已领取（任务，领取者）与已处理的事件号。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct BoardParts {
    /// 任务完成者。
    pub done: BTreeMap<String, u64>,
    /// 任务进度。
    pub progress: BTreeMap<String, u32>,
    /// 已领取（领取者为 0 表示全队一份）。
    pub claimed: BTreeSet<(String, u64)>,
    /// 已处理过的事件号。
    pub seen: BTreeSet<u64>,
}

impl TaskBoard {
    /// 取出可存档内容。
    pub fn parts(&self) -> BoardParts {
        BoardParts {
            done: self.done.clone(),
            progress: self.progress.clone(),
            claimed: self.claimed.clone(),
            seen: self.seen.clone(),
        }
    }

    /// 由存档内容重建；已领取的任务必须已完成，完成的任务必须有进度。
    pub fn from_parts(p: BoardParts) -> Result<Self, DataError> {
        let claimed_ok = p.claimed.iter().all(|(id, _)| p.done.contains_key(id));
        let done_ok = p
            .done
            .keys()
            .all(|id| p.progress.get(id).is_some_and(|n| *n > 0));
        if !claimed_ok || !done_ok {
            return Err(DataError("任务账本记录互相矛盾".into()));
        }
        Ok(Self {
            done: p.done,
            progress: p.progress,
            claimed: p.claimed,
            seen: p.seen,
        })
    }

    /// 记录一个事件，返回本次新完成的任务标识。未满足前置的任务不累计进度。
    pub fn apply(
        &mut self,
        tasks: &[LaterTask],
        event_id: u64,
        player: u64,
        ev: &LaterEvent,
    ) -> Vec<String> {
        let mut completed = Vec::new();
        if !self.seen.insert(event_id) {
            return completed;
        }
        for t in tasks {
            let target = t.goal.target();
            let add = t.goal.observe(ev);
            if target == 0 || add == 0 || self.done.contains_key(&t.id) || !self.unlocked(tasks, t)
            {
                continue;
            }
            let cur = self.progress.entry(t.id.clone()).or_default();
            *cur = cur.saturating_add(add).min(target);
            if *cur == target {
                self.done.insert(t.id.clone(), player);
                completed.push(t.id.clone());
            }
        }
        completed
    }

    /// 任务当前进度。
    pub fn progress(&self, id: &str) -> u32 {
        self.progress.get(id).copied().unwrap_or_default()
    }

    /// 团队完成该任务的玩家；未完成返回 `None`。
    pub fn done_by(&self, id: &str) -> Option<u64> {
        self.done.get(id).copied()
    }

    /// 前置是否已满足：可选前置任务不拦路，按已满足计。
    pub fn unlocked(&self, tasks: &[LaterTask], task: &LaterTask) -> bool {
        task.prereq.as_ref().is_none_or(|p| {
            p.met(&|id| {
                self.done.contains_key(id) || tasks.iter().any(|t| t.id == id && t.optional)
            })
        })
    }
}
