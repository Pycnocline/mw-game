//! 只读视图特征，`Domain::View` 即 `dyn PlayerRead`。

use crate::{PlayerCore, PlayersState};
use mw_items::{ItemRegistry, RecipeRegistry};
use std::sync::OnceLock;

/// 玩家域的只读视图。服务端由快照适配，单机由 `PlayState` 的借用字段适配。
pub trait PlayerRead {
    /// 物品表，用于键与句柄互转和堆叠上限。
    fn registry(&self) -> &ItemRegistry;
    /// 玩家当前状态，不在场为 `None`。
    fn core(&self, player: u64) -> Option<&PlayerCore>;
    /// 玩家修订，不在场为 0。
    fn rev(&self, player: u64) -> u64;
    /// 玩家当前是否处于潜行（蹲姿）状态；默认 `false`。
    /// 仅用于在线动作校验眼位，不进入存档或位姿协议结构。
    fn crouching(&self, _player: u64) -> bool {
        false
    }
    /// 合成格用的配方表。不提供就是空表，合成格取不出成品。
    fn recipes(&self) -> &RecipeRegistry {
        static NONE: OnceLock<RecipeRegistry> = OnceLock::new();
        NONE.get_or_init(RecipeRegistry::default)
    }
}

impl PlayerRead for PlayersState {
    fn registry(&self) -> &ItemRegistry {
        PlayersState::registry(self)
    }

    fn core(&self, player: u64) -> Option<&PlayerCore> {
        PlayersState::core(self, player)
    }

    fn rev(&self, player: u64) -> u64 {
        PlayersState::rev(self, player)
    }

    fn recipes(&self) -> &RecipeRegistry {
        &self.recipes
    }
}
