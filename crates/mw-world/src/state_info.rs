//! 方块在状态族里的位置。定义从 `state` 模块搬出，`state` 重新导出，公开路径不变。

use crate::block::BlockId;
use crate::state::StateKind;

/// 方块在状态族里的位置。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StateInfo {
    /// 族内第一个变体的编号。
    pub first: BlockId,
    /// 族的种类。
    pub kind: StateKind,
    /// 本方块在族内的序号。
    pub index: u8,
}
