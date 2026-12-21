//! 右键创造电源：能级零到七档循环，输出取该档一个口的额定功率（10×3^档），网络立即重建。
//!
//! 能级按位置存档（域 `line-states`），单机与联机共用“使用方块”钩子。

use crate::{Industry, UseHandler};
use mw_mod_factory::CREATIVE_NOTICES;
use mw_world::BlockPos;

fn usable(ind: &Industry, pos: BlockPos) -> bool {
    ind.shop.factory.power.is_creative_at(pos)
}

fn act(ind: &mut Industry, pos: BlockPos) -> bool {
    let factory = &mut ind.shop.factory;
    let Some(now) = factory.power.creative_tier(pos) else {
        return false;
    };
    let next = (usize::from(now) + 1) % CREATIVE_NOTICES.len();
    let Some(tier) = factory.set_creative_tier(pos, next as u8) else {
        return false;
    };
    ind.set_notice(CREATIVE_NOTICES[usize::from(tier)]);
    true
}

impl Industry {
    /// 登记创造电源的“使用”：换能级。
    pub fn register_creative_use(&mut self) {
        self.register_use(UseHandler { usable, act });
    }
}
