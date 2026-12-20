//! 任务书引导：五种任务目标类型、主线与专题章节、任务追踪侧栏。
//!
//! 全部为整数运算，只依赖事件与账本，不读墙钟；同样输入得到同样结果。
//! 与既有 [`crate::quest`] 的账本、事件、奖励检查配合使用。

use crate::{Book, Goal, Quest};

/// 任务书从游戏时间 0 起就在玩家手里，不需要解锁。
pub const QUEST_BOOK_FROM_MS: u64 = 0;
/// 追踪侧栏最多同时显示的任务数。
pub const MAX_TRACKED: usize = 3;
/// 基础沙盒阶段的主线章节，按先后顺序。
pub const SANDBOX_CHAPTERS: [&str; 5] = ["g0", "g1", "g2", "g3", "g4"];
/// 工业成长阶段的主线章节，按先后顺序。
pub const INDUSTRY_CHAPTERS: [&str; 5] = ["i1", "i2", "i3", "i4", "i5"];
/// 可选的专题章节，不阻挡主线。
pub const TOPIC_CHAPTERS: [&str; 6] = [
    "expedition",
    "breeding",
    "decor",
    "building",
    "combat",
    "navigation",
];

/// 任务只用这五种目标类型，全部由游戏事件判定，不收缴物品。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskType {
    /// 观察。
    Observe,
    /// 制作。
    Craft,
    /// 放置。
    Place,
    /// 抵达。
    Reach,
    /// 交付（交订单）。
    Deliver,
}

impl TaskType {
    /// 全部类型。
    pub const ALL: [TaskType; 5] = [
        TaskType::Observe,
        TaskType::Craft,
        TaskType::Place,
        TaskType::Reach,
        TaskType::Deliver,
    ];

    /// 数据里的键名，即 `base:quest_task_<键名>` 的后缀。
    pub fn key(self) -> &'static str {
        match self {
            TaskType::Observe => "observe",
            TaskType::Craft => "craft",
            TaskType::Place => "place",
            TaskType::Reach => "reach",
            TaskType::Deliver => "deliver",
        }
    }

    /// 按键名解析；五种之外返回 `None`。
    pub fn parse(key: &str) -> Option<TaskType> {
        TaskType::ALL.into_iter().find(|t| t.key() == key)
    }

    /// 任务目标属于哪种类型：获得算观察，成形算制作，其余一一对应。
    pub fn of_goal(goal: &Goal) -> TaskType {
        match goal {
            Goal::Obtain(_) => TaskType::Observe,
            Goal::Form(_) => TaskType::Craft,
            Goal::Place(_) => TaskType::Place,
            Goal::Reach(_) => TaskType::Reach,
            Goal::Deliver { .. } => TaskType::Deliver,
        }
    }

    /// 任务只观察事件，从不收缴物品。
    pub fn consumes_items(self) -> bool {
        false
    }
}

/// 章节所属阶段。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// 基础沙盒（G0 至 G4）。
    Sandbox,
    /// 工业成长（I1 至 I5）。
    Industry,
    /// 可选专题。
    Topic,
}

/// 章节所属阶段；不认识的章节返回 `None`。
pub fn stage_of(chapter: &str) -> Option<Stage> {
    if SANDBOX_CHAPTERS.contains(&chapter) {
        Some(Stage::Sandbox)
    } else if INDUSTRY_CHAPTERS.contains(&chapter) {
        Some(Stage::Industry)
    } else if TOPIC_CHAPTERS.contains(&chapter) {
        Some(Stage::Topic)
    } else {
        None
    }
}

/// 是否主线章节。专题章节可选，不阻挡主线。
pub fn is_mainline(chapter: &str) -> bool {
    matches!(stage_of(chapter), Some(Stage::Sandbox | Stage::Industry))
}

/// 一章的进度：（已完成数，任务总数）。
pub fn chapter_progress(quests: &[Quest], book: &Book, chapter: &str) -> (u32, u32) {
    let all = quests.iter().filter(|q| q.chapter == chapter);
    let total = all.clone().count() as u32;
    let done = all.filter(|q| book.team_done(&q.id).is_some()).count() as u32;
    (done, total)
}

/// 一章里带星标的关键任务 id，按出现顺序。
pub fn key_tasks<'a>(quests: &'a [Quest], chapter: &str) -> Vec<&'a str> {
    quests
        .iter()
        .filter(|q| q.chapter == chapter && q.star)
        .map(|q| q.id.as_str())
        .collect()
}

/// 主线上还没完成的非可选任务 id，按先后顺序排列的章节、再按任务顺序；专题章节与可选任务不计。
pub fn mainline_pending<'a>(quests: &'a [Quest], book: &Book) -> Vec<&'a str> {
    SANDBOX_CHAPTERS
        .iter()
        .chain(INDUSTRY_CHAPTERS.iter())
        .flat_map(|c| quests.iter().filter(move |q| q.chapter == *c))
        .filter(|q| !q.optional && book.team_done(&q.id).is_none())
        .map(|q| q.id.as_str())
        .collect()
}

/// 追踪失败的原因。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackError {
    /// 已经在追踪 3 个任务。
    Full,
    /// 这个任务已在追踪中。
    Already,
}

/// 屏幕侧栏的任务追踪。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Tracker {
    ids: Vec<String>,
}

impl Tracker {
    /// 追踪一个任务，最多 3 个。
    pub fn track(&mut self, id: &str) -> Result<(), TrackError> {
        if self.ids.iter().any(|t| t == id) {
            return Err(TrackError::Already);
        }
        if self.ids.len() >= MAX_TRACKED {
            return Err(TrackError::Full);
        }
        self.ids.push(id.to_owned());
        Ok(())
    }

    /// 取消追踪一个任务，返回是否在追踪中。
    pub fn untrack(&mut self, id: &str) -> bool {
        let before = self.ids.len();
        self.ids.retain(|t| t != id);
        self.ids.len() != before
    }

    /// 一键关闭：清空全部追踪。
    pub fn close_all(&mut self) {
        self.ids.clear();
    }

    /// 侧栏要显示的任务：追踪中且团队尚未完成的，按追踪顺序。已完成的自动移出。
    pub fn visible(&mut self, book: &Book) -> Vec<&str> {
        self.ids.retain(|id| book.team_done(id).is_none());
        self.ids.iter().map(String::as_str).collect()
    }
}

/// 目标处的方向提示：水平面上从玩家指向目标的各轴符号（东西、南北，取 -1、0、1）；
/// 已在目标格上返回 `None`。
pub fn direction_hint(player: (i32, i32), target: (i32, i32)) -> Option<(i32, i32)> {
    let hint = (
        (target.0 - player.0).signum(),
        (target.1 - player.1).signum(),
    );
    (hint != (0, 0)).then_some(hint)
}
