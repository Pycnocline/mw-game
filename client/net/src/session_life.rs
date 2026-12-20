//! 联机会话的生命类发送入口：进食、开门、睡觉、重生。回执与失败走统一的 `SessionEvent::CommandAck` 与
//! `SessionEvent::CommandErr`，按返回的预测号对应。

use crate::{NetSession, PredictionId, SessionCmd};

impl NetSession {
    /// 吃主背包第 `slot` 格的食物一份。入队失败返回 `None`。
    pub fn eat(&self, slot: u16) -> Option<PredictionId> {
        self.send(SessionCmd::Eat { slot })
    }

    /// 切换 `lower`（下半格）处的木门，上下两半由服务端一起改。
    pub fn toggle_door(&self, lower: [i32; 3]) -> Option<PredictionId> {
        self.send(SessionCmd::Door { lower })
    }

    /// 睡在 `bed` 处的床上。
    pub fn sleep_in_bed(&self, bed: [i32; 3]) -> Option<PredictionId> {
        self.send(SessionCmd::Sleep { bed })
    }

    /// 死后重生。确认（`CommandAck`）之后随即发出 [`crate::SessionEvent::Spawn`]，带服务端放下的新位置；
    /// 玩家活着时被拒。
    pub fn respawn(&self) -> Option<PredictionId> {
        self.send(SessionCmd::Respawn)
    }
}
