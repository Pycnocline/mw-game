//! 手摇发电机：右键转动一次，往发电缓冲里加一份能量（暂定每次 100 单位，上限 5 单位/秒，见分片说明）。
//! 能量只落在电网缓冲里，随工厂域存档，按游戏时间烧完，所以单机与联机行为相同。

use crate::{Industry, UseHandler};
use mw_world::BlockPos;

fn usable(industry: &Industry, pos: BlockPos) -> bool {
    industry.shop.factory.power.is_manual(pos)
}

fn act(industry: &mut Industry, pos: BlockPos) -> bool {
    let factory = &mut industry.shop.factory;
    factory.power.turn(factory.plant.grid_mut(), pos)
}

/// 每个工场出生时自带的第一个使用处理者。
pub(crate) const HANDLER: UseHandler = UseHandler { usable, act };
