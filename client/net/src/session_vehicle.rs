//! 会话里单独来回问的入口：载具和机器动静。
use crate::{NetSession, WorkerMsg};
use mw_network::authority::{HelmAsk, VehicleAsk};
use mw_world::ChunkPos;

impl NetSession {
    /// 下一次问周围载具时带什么，只留最新一份；`None` 是还没进场，不问。
    /// 回复以 [`crate::SessionEvent::Vehicles`] 到达。
    pub fn ask_vehicles(&self, ask: Option<VehicleAsk>) {
        self.vehicles.send_if_modified(|old| {
            let changed = *old != ask;
            *old = ask;
            changed
        });
    }

    /// 自己开的载具的按键，只留最新一份；没在开为 `None`，不发。
    /// 回复以 [`crate::SessionEvent::Helm`] 到达。
    pub fn steer(&self, ask: Option<HelmAsk>) {
        self.helm.send_if_modified(|old| {
            let changed = *old != ask;
            *old = ask;
            changed
        });
    }

    /// 问这些主格上的机器在不在转，一份名单问一次，最多 [`crate::MAX_MOTIONS`] 台。
    /// 回复以 [`crate::SessionEvent::Motions`] 到达；问不到就没有回复。
    pub fn ask_motions(&self, cells: Vec<[i32; 3]>) {
        self.motions.send_replace(cells);
    }

    /// 这些区块可能刚变过，马上重新取。没显示的不取。
    pub fn refresh_chunks(&self, chunks: Vec<ChunkPos>) {
        if !chunks.is_empty() {
            let _ = self.cmd_tx.send(WorkerMsg::RefreshChunks(chunks));
        }
    }
}
