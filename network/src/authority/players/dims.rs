//! 玩家所在维度与各维度的上次离开位置。

use super::{Carry, Players};
use mw_session::PlayerId;

impl Players {
    /// 玩家当前所在维度。
    pub(in crate::authority) fn dimension(&self, player: PlayerId) -> &str {
        match self.carry.get(&player.0) {
            Some(c) if !c.dimension.is_empty() => &c.dimension,
            _ => mw_player_store::MAIN_DIMENSION,
        }
    }

    /// 玩家上次离开维度 `dim` 时的脚底位置。
    pub(in crate::authority) fn remembered(&self, player: PlayerId, dim: &str) -> Option<[f64; 3]> {
        self.carry.get(&player.0)?.at.get(dim).copied()
    }

    /// 记下换维：稳定修订加一，下次存档写进分片。`leave` 是离开原维度时的位置，一并记下
    /// （记忆表满了就不记新维度）。玩家不在场时无效果。
    pub(in crate::authority) fn change_dimension(
        &mut self,
        player: PlayerId,
        dim: &str,
        leave: Option<[f64; 3]>,
    ) {
        let Some(c) = self.carry.get_mut(&player.0) else {
            return;
        };
        if let Some(pos) = leave {
            let from = c.dimension_of().to_owned();
            if c.at.contains_key(&from) || c.at.len() < mw_player_store::MAX_REMEMBERED {
                c.at.insert(from, pos);
            }
        }
        c.dimension = dim.to_owned();
        c.extra_rev += 1;
    }

    /// 只改所在维度，不记位置（登录回退）。
    pub(in crate::authority) fn set_dimension(&mut self, player: PlayerId, dim: &str) {
        self.change_dimension(player, dim, None);
    }
}

impl Carry {
    fn dimension_of(&self) -> &str {
        if self.dimension.is_empty() {
            mw_player_store::MAIN_DIMENSION
        } else {
            &self.dimension
        }
    }
}
