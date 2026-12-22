//! 右键出力优先级调节器：默认、一、二、三档循环，贴着它的电源、储能和机器立即按新档运行。
//!
//! 设置按位置存档（域 `line-states`），单机与联机共用“使用方块”钩子。

use crate::{Industry, UseHandler};
use mw_mod_factory::PRIORITY_NOTICES;
use mw_world::{BlockPos, BlockRegistry, Registry};

const BLOCK: &str = "base:charge_priority_controller";

fn usable(ind: &Industry, pos: BlockPos) -> bool {
    ind.shop.factory.power.is_controller_at(pos)
}

fn act(ind: &mut Industry, pos: BlockPos) -> bool {
    let factory = &mut ind.shop.factory;
    let next = (usize::from(factory.power.controller_setting(pos)) + 1) % PRIORITY_NOTICES.len();
    if !factory.set_controller(pos, next as u8) {
        return false;
    }
    ind.set_notice(PRIORITY_NOTICES[next]);
    true
}

impl Industry {
    /// 认下调节器方块并登记它的“使用”；内容里没有这个方块时什么也不做。
    pub fn register_priority_use(&mut self, registry: &Registry) {
        if let Some(block) = registry.lookup(BLOCK) {
            self.shop.factory.power.register_controller(block);
            self.register_use(UseHandler { usable, act });
        }
    }
}
