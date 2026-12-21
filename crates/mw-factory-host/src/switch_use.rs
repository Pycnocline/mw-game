//! 右键线路开关：断开或接通这一段线路；右键单向阀：翻转方向。网络立即重建。
//!
//! 开关状态按位置存档（域 `line-states`），单机与联机共用“使用方块”钩子，联机按工厂日志顺序执行。

use crate::{Industry, UseHandler};
use mw_mod_factory::{DIODE_DEFAULT, DIODE_FLIPPED, SWITCH_CLOSED, SWITCH_OPEN};
use mw_world::BlockPos;

fn usable(ind: &Industry, pos: BlockPos) -> bool {
    ind.shop.factory.cables.is_switch_at(pos)
}

fn act(ind: &mut Industry, pos: BlockPos) -> bool {
    let Some(open) = ind.shop.factory.toggle_switch(pos) else {
        return false;
    };
    ind.set_notice(if open { SWITCH_OPEN } else { SWITCH_CLOSED });
    true
}

impl Industry {
    /// 登记线路开关的“使用”：断开与接通。
    pub fn register_switch_use(&mut self) {
        self.register_use(UseHandler { usable, act });
    }
}

fn diode_usable(ind: &Industry, pos: BlockPos) -> bool {
    ind.shop.factory.cables.is_diode_at(pos)
}

fn diode_act(ind: &mut Industry, pos: BlockPos) -> bool {
    let Some(flipped) = ind.shop.factory.flip_diode(pos) else {
        return false;
    };
    ind.set_notice(if flipped {
        DIODE_FLIPPED
    } else {
        DIODE_DEFAULT
    });
    true
}

impl Industry {
    /// 登记单向阀的“使用”：翻转方向。
    pub fn register_diode_use(&mut self) {
        self.register_use(UseHandler {
            usable: diode_usable,
            act: diode_act,
        });
    }
}
