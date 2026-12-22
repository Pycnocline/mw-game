//! 会话里和载具有关的入口。
use crate::{NetSession, WorkerMsg};
use mw_network::authority::VehicleAsk;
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

    /// 这些区块可能刚变过，马上重新取。没显示的不取。
    pub fn refresh_chunks(&self, chunks: Vec<ChunkPos>) {
        if !chunks.is_empty() {
            let _ = self.cmd_tx.send(WorkerMsg::RefreshChunks(chunks));
        }
    }
}
