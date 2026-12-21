//! 右键远程输电站配对：先点一端，再点另一端；点已配对的站拆开这一对。
//!
//! 第一端只记在 [`Industry`] 里，不存档；联机按工厂日志顺序执行，重放结果一致。
//! 没有地方弹提示，所以状态靠两端是否配上电来看：配好后两端的机器窗口不再报“没有供电”。

use crate::{Industry, UseHandler};
use mw_mod_factory::{
    REMOTE_CANCELLED, REMOTE_FAILED, REMOTE_PAIRED, REMOTE_SELECTED, REMOTE_UNPAIRED,
};
use mw_world::BlockPos;

fn usable(ind: &Industry, pos: BlockPos) -> bool {
    ind.shop.factory.cables.is_remote_station(pos)
}

fn act(ind: &mut Industry, pos: BlockPos) -> bool {
    let (ok, key) = toggle(ind, pos);
    ind.set_notice(key);
    ok
}

fn toggle(ind: &mut Industry, pos: BlockPos) -> (bool, &'static str) {
    let factory = &mut ind.shop.factory;
    if factory.cables.remote_partner(pos).is_some() {
        ind.pending_remote = None;
        return (factory.unpair_remote(pos), REMOTE_UNPAIRED);
    }
    match ind.pending_remote.take() {
        // 再点同一座：取消选择。
        Some(first) if first == pos => (true, REMOTE_CANCELLED),
        Some(first) if factory.cables.is_remote_station(first) => {
            if factory.pair_remote(first, pos).is_ok() {
                (true, REMOTE_PAIRED)
            } else {
                (false, REMOTE_FAILED)
            }
        }
        // 第一端已被拆掉：这一座当作新的第一端。
        _ => {
            ind.pending_remote = Some(pos);
            (true, REMOTE_SELECTED)
        }
    }
}

impl Industry {
    /// 登记远程站的“使用”：配对与拆对。
    pub fn register_remote_use(&mut self) {
        self.register_use(UseHandler { usable, act });
    }
}
