//! 已安装区块按固定批次复查访问权。清理缓存、未完成分页和主线程显示走同一条事件队列。
use super::{SessionEvent, Worker};
use mw_world::ChunkPos;
use std::collections::BTreeSet;

impl Worker {
    pub(super) fn invalidate_scene(&mut self, pos: ChunkPos) {
        self.pending_installs.remove(&pos);
        self.wildlife.forget(pos);
        let cached = self.source.remove_cached(pos);
        if self.views.remove(&pos).is_some() || cached {
            self.emit(SessionEvent::ChunkRevoked { pos });
        }
    }
    pub(super) fn reset_scenes(&mut self) {
        self.pending_installs.clear();
        self.wildlife = Default::default();
        self.decks = Default::default();
        self.source.clear_cache();
        for pos in std::mem::take(&mut self.views).into_keys() {
            self.emit(SessionEvent::ChunkRevoked { pos });
        }
    }

    pub(super) async fn sync_wildlife(&mut self) {
        let interest: BTreeSet<_> = self.views.keys().copied().collect();
        self.wildlife.retain(&interest);
        let list: Vec<_> = interest.into_iter().collect();
        // 即使初次入场时还没有地形，也先取环境基线。
        for batch in list.chunks(64).chain(list.is_empty().then_some(&[][..])) {
            match self
                .client
                .fetch_wildlife(self.cfg.mode, &mut self.wildlife, batch)
                .await
            {
                Ok(denied) => {
                    for pos in denied {
                        self.invalidate_scene(pos);
                    }
                }
                Err(e) => {
                    if self
                        .recover_dimension(mw_network::RequestError::of(&e))
                        .await
                    {
                        return;
                    }
                    self.enter_reconnect(e.to_string());
                    return;
                }
            }
        }
        if let Some(view) = self.wildlife.view() {
            let villagers = view.actors.iter().any(|a| a.kind == "base:villager");
            self.emit(SessionEvent::Wildlife(view));
            if villagers {
                self.sync_village().await;
            }
        }
    }

    /// 取村庄记录。取不到就等下一轮，连接问题由生物同步处理。
    async fn sync_village(&mut self) {
        if let Ok(data) = self.client.fetch_village(self.cfg.mode).await {
            self.emit(SessionEvent::Village(data));
        }
    }
}
