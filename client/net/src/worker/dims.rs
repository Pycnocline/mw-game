//! 换维：权威端推进玩家的 `dim_epoch` 后，旧代次的请求被拒、迟到的回复被丢弃。
//! 这里重新取得当前作用域，清掉旧维度的客户端缓存，并把新作用域交给主线程。
use super::Worker;
use crate::SessionEvent;
use mw_network::{dimension::DimScope, RequestError};

impl Worker {
    /// `code` 是维度过期（请求代次过低或回复迟到）时重新取回作用域并清理，返回 `true`，
    /// 调用方应放弃本次请求，稍后按新作用域重来。其他错误返回 `false`，不做任何事。
    pub(super) async fn recover_dimension(&mut self, code: Option<RequestError>) -> bool {
        if code != Some(RequestError::StaleDimension) {
            return false;
        }
        let before = self.client.scope();
        // 入场请求回传权威端记录的作用域，并写入客户端。
        match self.client.fetch_spawn(self.cfg.mode).await {
            Ok(spawn) if spawn.scope != before => self.dimension_changed(spawn.scope),
            // 作用域没变（迟到的包已被丢弃），无需清理。
            Ok(_) => {}
            Err(e) => self.enter_reconnect(e.to_string()),
        }
        true
    }

    /// 旧维度的区块、视图、生物镜像和待取队列一律作废，随后发出 [`SessionEvent::DimensionChanged`]。
    pub(super) fn dimension_changed(&mut self, scope: DimScope) {
        self.reset_scenes();
        self.reset_actors();
        self.cooldowns.clear();
        self.pending_chunks.clear();
        self.collision.clear();
        self.emit(SessionEvent::DimensionChanged { scope });
    }
}
