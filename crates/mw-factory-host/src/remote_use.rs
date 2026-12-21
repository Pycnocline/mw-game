//! 右键远程输电站配对：先点一端，再点另一端；点已配对的站拆开这一对。
//!
//! 第一端只记在 [`Industry`] 里，不存档；联机按工厂日志顺序执行，重放结果一致。
//! 没有地方弹提示，所以状态靠两端是否配上电来看：配好后两端的机器窗口不再报“没有供电”。

use crate::{Industry, UseHandler};
use mw_world::BlockPos;

/// 提示语在语言文件里的键。
const KEY_SELECTED: &str = "play.factory.remote.selected";
const KEY_CANCELLED: &str = "play.factory.remote.cancelled";
const KEY_PAIRED: &str = "play.factory.remote.paired";
const KEY_UNPAIRED: &str = "play.factory.remote.unpaired";
const KEY_FAILED: &str = "play.factory.remote.failed";

fn usable(ind: &Industry, pos: BlockPos) -> bool {
    ind.shop.factory.cables.is_remote_station(pos)
}

fn act(ind: &mut Industry, pos: BlockPos) -> bool {
    let (ok, key) = toggle(ind, pos);
    ind.notice = Some(key);
    ok
}

fn toggle(ind: &mut Industry, pos: BlockPos) -> (bool, &'static str) {
    let factory = &mut ind.shop.factory;
    if factory.cables.remote_partner(pos).is_some() {
        ind.pending_remote = None;
        return (factory.unpair_remote(pos), KEY_UNPAIRED);
    }
    match ind.pending_remote.take() {
        // 再点同一座：取消选择。
        Some(first) if first == pos => (true, KEY_CANCELLED),
        Some(first) if factory.cables.is_remote_station(first) => {
            if factory.pair_remote(first, pos).is_ok() {
                (true, KEY_PAIRED)
            } else {
                (false, KEY_FAILED)
            }
        }
        // 第一端已被拆掉：这一座当作新的第一端。
        _ => {
            ind.pending_remote = Some(pos);
            (true, KEY_SELECTED)
        }
    }
}

impl Industry {
    /// 登记远程站的“使用”：配对与拆对。
    pub fn register_remote_use(&mut self) {
        self.register_use(UseHandler { usable, act });
    }
}
