//! 容器域的意图与计划：纯数据。

use mw_runtime::action::ResKey;

/// 容器种类。箱子与遗物箱创建后不再区分，存档里都是普通箱子；遗物箱只是由死亡流程创建。熔炉带燃烧状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// 普通箱子。
    Chest,
    /// 遗物箱。
    Relic,
    /// 熔炉：固定四格，带空燃烧状态。创建时格数必须是 [`crate::FURNACE_SLOTS`]。
    Furnace,
}

/// 转移方向。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    /// 容器到玩家：容器一侧减少。
    ToPlayer,
    /// 玩家到容器：容器一侧增加。
    FromPlayer,
}

/// 纯数据意图。`expect` 是请求读到的该坐标修订，不符则 `Stale`；`None` 不核对。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Intent {
    /// 在空坐标创建容器，格数 1 至 [`crate::MAX_SLOTS`]。
    Create {
        /// 坐标。
        pos: [i32; 3],
        /// 种类。
        kind: Kind,
        /// 格数。
        slots: u32,
    },
    /// 清空并移除容器，全部内容经计划交给编排层。
    Clear {
        /// 坐标。
        pos: [i32; 3],
        /// 预期修订。
        expect: Option<u64>,
    },
    /// 容器一侧的转移。
    Transfer {
        /// 坐标。
        pos: [i32; 3],
        /// 槽位序号。
        slot: u32,
        /// 件数，整份成功或整份拒绝。
        count: u32,
        /// 方向。
        dir: Dir,
        /// 物品键：取出时须等于槽内物品，放入时是玩家拿出的物品。
        key: ResKey,
        /// 预期修订。
        expect: Option<u64>,
    },
    /// 把一格的内容由 `from` 换成 `to`（光标点选）。`from` 必须等于现有内容，否则拒绝。
    /// 玩家一侧的账由编排层经光标补齐，所以本域只按差额记账。
    Swap {
        /// 坐标。
        pos: [i32; 3],
        /// 槽位序号。
        slot: u32,
        /// 核对时看到的原内容。
        from: Option<(ResKey, u32)>,
        /// 写入的新内容，数量不得超过单格上限（原内容超限时只许变少）。
        to: Option<(ResKey, u32)>,
        /// 预期修订。
        expect: Option<u64>,
    },
    /// 放入一批物品（遗物箱），整批放得下才成功。
    Put {
        /// 坐标。
        pos: [i32; 3],
        /// 物品与件数。
        stacks: Vec<(ResKey, u32)>,
        /// 预期修订。
        expect: Option<u64>,
    },
}

/// 域内计划，纯数据。`Clear` 带核对时看到的全部内容，`apply` 时容器若已变则拒绝。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Plan {
    /// 创建。
    Create {
        /// 坐标。
        pos: [i32; 3],
        /// 格数。
        slots: u32,
        /// 是否熔炉：提交时带上空的燃烧状态。
        furnace: bool,
    },
    /// 清空移除。
    Clear {
        /// 坐标。
        pos: [i32; 3],
        /// 原有内容：槽位序号、物品键、件数，按槽位升序。
        contents: Vec<(u32, ResKey, u32)>,
    },
    /// 转移。
    Transfer {
        /// 坐标。
        pos: [i32; 3],
        /// 槽位序号。
        slot: u32,
        /// 件数。
        count: u32,
        /// 方向。
        dir: Dir,
        /// 物品键。
        key: ResKey,
    },
    /// 换格。
    Swap {
        /// 坐标。
        pos: [i32; 3],
        /// 槽位序号。
        slot: u32,
        /// 原内容。
        from: Option<(ResKey, u32)>,
        /// 新内容。
        to: Option<(ResKey, u32)>,
    },
    /// 放入。
    Put {
        /// 坐标。
        pos: [i32; 3],
        /// 物品与件数。
        stacks: Vec<(ResKey, u32)>,
    },
}

impl Plan {
    /// `Clear` 计划交出的内容，供编排层转入背包或掉落；其他计划为空。
    pub fn contents(&self) -> &[(u32, ResKey, u32)] {
        match self {
            Plan::Clear { contents, .. } => contents,
            _ => &[],
        }
    }
}
