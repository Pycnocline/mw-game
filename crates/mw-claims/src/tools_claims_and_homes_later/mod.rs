//! 领地与回家（后期）内容组：门锁与钥匙、信件与邮箱、家标记与预热、队伍聊天、
//! 挂机标记、进入提示、清理预告、返回死亡点、个人统计、圈地界面与队伍面板的规则。
//! 纯逻辑、整数运算，时间由调用方以毫秒传入；不新增依赖，权限判断复用 [`crate::Registry`]。

mod anchor;
mod lock;
mod mail;
mod social;
mod world;

pub use anchor::*;
pub use lock::*;
pub use mail::*;
pub use social::*;
pub use world::*;

use crate::{tier_allows, Action, Tier};

/// 权限档“成员”能做的事：全部。
pub const PERM_MEMBER: [Action; 8] = [
    Action::View,
    Action::OpenDoor,
    Action::UsePublicTerminal,
    Action::OpenChest,
    Action::UseMachine,
    Action::UseItem,
    Action::Place,
    Action::Break,
];
/// 权限档“访客”能做的事：开门与使用公共终端（外加查看）。
pub const PERM_GUEST: [Action; 3] = [Action::View, Action::OpenDoor, Action::UsePublicTerminal];
/// 权限档“其他”能做的事：只能看。
pub const PERM_OTHER: [Action; 1] = [Action::View];

/// 某权限档的完整许可表，与 [`tier_allows`] 保持一致。
pub fn perm_actions(t: Tier) -> Vec<Action> {
    PERM_MEMBER
        .into_iter()
        .filter(|&a| tier_allows(t, a))
        .collect()
}
