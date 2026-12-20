//! 联机会话的合成类发送入口：取成品、清合成格、丢出、创造取物与带朝向放置。回执与失败走统一的
//! `SessionEvent::CommandAck` 与 `SessionEvent::CommandErr`，按返回的预测号对应。

use crate::{NetSession, PredictionId, SessionCmd};

impl NetSession {
    /// 取 `dim` 边长合成格的成品，`mode` 0 做一份放到光标、1 反复做。
    pub fn craft(&self, dim: u8, mode: u8) -> Option<PredictionId> {
        self.send(SessionCmd::Craft { dim, mode })
    }

    /// 关窗：合成格与光标上的物品退回背包。
    pub fn clear_grid(&self) -> Option<PredictionId> {
        self.send(SessionCmd::GridClear)
    }

    /// 从手持格（`from` 0）或光标（`from` 1）向 `aim` 方向丢出 `count` 件。
    pub fn throw_items(&self, from: u8, count: u32, aim: [u16; 2]) -> Option<PredictionId> {
        self.send(SessionCmd::Throw { from, count, aim })
    }

    /// 创造物品栏取物。
    pub fn palette(&self, item: u32, button: u8) -> Option<PredictionId> {
        self.send(SessionCmd::Palette { item, button })
    }

    /// 点击 `pos` 的 `face` 面放置手持方块，`look` 是放置环境编码（或 `LOOK_NONE`）。
    pub fn use_block(&self, pos: [i32; 3], face: u8, look: u8) -> Option<PredictionId> {
        self.send(SessionCmd::UseBlock { pos, face, look })
    }
}
