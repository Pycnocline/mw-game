//! 通用的“使用方块”钩子：右键转动之类不开窗口的交互。
//!
//! 工业线（电力的手摇、以后的拉杆之类）各自登记一个 [`UseHandler`]：`usable` 回答某个坐标上的
//! 方块是不是它的，`act` 执行一次使用。两者都是函数指针，不带状态：效果只能落在 [`Industry`] 里，
//! 随工厂域一起存档，所以单机与服务端、重放与实机的结果一致。
//!
//! 单机右键直接调 [`Industry::use_block`]；联机走工厂命令 `Kind::Use`（线上种类 5），
//! 服务端的核对问 [`Industry::usable`]，提交时调 [`Industry::use_block`]，同样写入工厂日志。
//! `act` 要用的游戏时间取 [`Industry::now_ms`]，不读墙钟。

use crate::Industry;
use mw_world::BlockPos;

/// 一类可使用方块的处理者。
#[derive(Clone, Copy)]
pub struct UseHandler {
    /// 这个坐标上的方块是不是本处理者管的。只读，不改状态。
    pub usable: fn(&Industry, BlockPos) -> bool,
    /// 执行一次使用；返回是否有效果。只在 `usable` 为真时调用。
    pub act: fn(&mut Industry, BlockPos) -> bool,
}

impl Industry {
    /// 登记一个处理者；先登记的先问。
    pub fn register_use(&mut self, handler: UseHandler) {
        self.handlers_mut().push(handler);
    }

    /// 该坐标上的方块是否有处理者认领。
    pub fn usable(&self, pos: BlockPos) -> bool {
        self.handlers().iter().any(|h| (h.usable)(self, pos))
    }

    /// 使用该坐标上的方块：第一个认领的处理者执行，返回是否有效果。没人认领为 `false`。
    pub fn use_block(&mut self, pos: BlockPos) -> bool {
        let found = self
            .handlers()
            .iter()
            .find(|h| (h.usable)(self, pos))
            .copied();
        found.is_some_and(|h| (h.act)(self, pos))
    }
}
