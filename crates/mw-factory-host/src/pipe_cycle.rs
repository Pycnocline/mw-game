//! 限量管与传输节点的右键：每点一次换一档，提示语说明现在的档位。
//!
//! 限量管在“关、1、4、8、16、32、64”之间轮换；传输节点装的提速件数在 0 到 3 之间轮换。
//! 任意数字或名单走 `Kind::Configure`（`limit:`、`node:`）；右键只是不开窗口的快捷档位，
//! 单机与联机共用，效果写进工厂域，结果提示随联机回执回到客户端。

use crate::{Industry, UseHandler};
use mw_mod_factory::{KIT_NOTICES, LIMIT_NOTICES, LIMIT_STEPS};
use mw_mod_logistics::site::MAX_KITS;
use mw_world::BlockPos;

fn usable(ind: &Industry, pos: BlockPos) -> bool {
    ind.pipes().is_limiter(pos) || ind.pipes().is_node(pos)
}

fn act(ind: &mut Industry, pos: BlockPos) -> bool {
    if ind.pipes().is_limiter(pos) {
        let now = ind.pipes().limit_at(pos).unwrap_or(0);
        let at = LIMIT_STEPS.iter().position(|&s| s == now).unwrap_or(0);
        let next = (at + 1) % LIMIT_STEPS.len();
        if ind.pipes.set_limit(pos, LIMIT_STEPS[next]).is_err() {
            return false;
        }
        ind.set_notice(LIMIT_NOTICES[next]);
        return true;
    }
    let next = (ind.pipes().node_kits(pos) + 1) % (MAX_KITS + 1);
    if ind.pipes.set_node_kits(pos, next).is_err() {
        return false;
    }
    ind.set_notice(KIT_NOTICES[usize::from(next)]);
    true
}

/// 每个工场出生时自带的使用处理者。
pub(crate) const HANDLER: UseHandler = UseHandler { usable, act };
