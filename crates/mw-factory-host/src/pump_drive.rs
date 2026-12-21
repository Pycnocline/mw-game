//! 抽取管的驱动件：右键手摇柄抽一包，右键发条盒上满发条。
//!
//! 规则在 `mw-mod-logistics` 的管线站点里，这里只把右键接成使用方块钩子，
//! 单机与联机共用，用的是工厂的游戏时间。

use crate::{Industry, UseHandler};
use mw_world::BlockPos;

fn usable(industry: &Industry, pos: BlockPos) -> bool {
    industry.pipes().is_usable_part(pos)
}

fn act(industry: &mut Industry, pos: BlockPos) -> bool {
    let now = industry.now_ms();
    industry.pipes.actuate(pos, now)
}

/// 每个工场出生时自带的第二个使用处理者。
pub(crate) const HANDLER: UseHandler = UseHandler { usable, act };
