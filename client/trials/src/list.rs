//! 场景分类表：每个场景必须写在某一类的文件里，菜单按类分入口。
//!
//! 加场景时在对应类别的文件里加一项；加类别时新建一个文件并在 [`GROUPS`] 加一行，
//! 再补 `ui.trial.group.<标识>.name|desc` 两个语言包键。

mod action;
mod factory;
mod farm;
mod logistics;
mod magic;
mod mega;
mod travel;
mod visuals;

use crate::Trial;

/// 一类场景，对应试玩页里的一个入口。
pub struct Group {
    /// 稳定标识。
    pub id: &'static str,
    /// 这一类的场景，按菜单里的顺序。
    pub trials: &'static [Trial],
}

/// 全部类别，按菜单里的顺序。
pub const GROUPS: &[Group] = &[
    Group {
        id: "factory",
        trials: factory::TRIALS,
    },
    Group {
        id: "farm",
        trials: farm::TRIALS,
    },
    Group {
        id: "logistics",
        trials: logistics::TRIALS,
    },
    Group {
        id: "magic",
        trials: magic::TRIALS,
    },
    Group {
        id: "travel",
        trials: travel::TRIALS,
    },
    Group {
        id: "mega",
        trials: mega::TRIALS,
    },
    Group {
        id: "action",
        trials: action::TRIALS,
    },
    Group {
        id: "visuals",
        trials: visuals::TRIALS,
    },
];

/// 全部场景，按类别和菜单里的顺序。
pub fn all() -> impl Iterator<Item = &'static Trial> {
    GROUPS.iter().flat_map(|g| g.trials)
}
