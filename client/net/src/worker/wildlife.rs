//! 已安装区块按固定批次复查访问权。清理缓存、未完成分页和主线程显示走同一条事件队列。
use super::polls::Polled;
use super::{SessionEvent, Worker};
use mw_network::authority::WildlifeClient;
use mw_world::ChunkPos;
use std::collections::BTreeSet;
use std::future::Future;

impl Worker {
    pub(super) fn invalidate_scene(&mut self, pos: ChunkPos) {
        self.stop_fetching(pos);
        self.pending_installs.remove(&pos);
        self.wildlife.forget(pos);
        self.polls.forgotten.push(pos);
        let cached = self.source.remove_cached(pos);
        if self.views.remove(&pos).is_some() || cached {
            self.emit(SessionEvent::ChunkRevoked { pos });
        }
    }
    pub(super) fn reset_scenes(&mut self) {
        self.polls.restart();
        self.pending_installs.clear();
        self.wildlife = Default::default();
        self.decks = Default::default();
        self.source.clear_cache();
        self.barriers.clear();
        if let Some(fetcher) = &mut self.fetcher {
            let _ = fetcher.ask.send(super::fetcher::Ask::Clear);
            // 已经交回、还没装的是旧场景的。装进来的若是“没有变化”，这一块就再也不会报给主线程。
            while fetcher.done.try_recv().is_ok() {}
        }
        for pos in std::mem::take(&mut self.views).into_keys() {
            self.emit(SessionEvent::ChunkRevoked { pos });
        }
    }

    /// 立刻做一次生物同步并应用。
    #[cfg(test)]
    pub(super) async fn sync_wildlife(&mut self) {
        let polled = self.wildlife_job().await;
        self.apply_polled(polled).await;
    }

    /// 镜像借给后台任务，回来时由 [`Self::apply_wildlife`] 还上。
    pub(super) fn wildlife_job(&mut self) -> impl Future<Output = Polled> + Send + 'static {
        let interest: BTreeSet<_> = self.views.keys().copied().collect();
        let mut mirror = std::mem::take(&mut self.wildlife);
        mirror.retain(&interest);
        self.polls.forgotten.clear();
        let list = self.wildlife_batches(interest.into_iter().collect());
        let (client, mode) = (self.client.clone(), self.cfg.mode);
        async move {
            let mut denied = Vec::new();
            // 即使初次入场时还没有地形，也先取环境基线。
            for batch in list.chunks(64).chain(list.is_empty().then_some(&[][..])) {
                match client.fetch_wildlife(mode, &mut mirror, batch).await {
                    Ok(more) => denied.extend(more),
                    Err(e) => {
                        return Polled::Wildlife {
                            mirror: Box::new(mirror),
                            result: Err(e),
                            village: None,
                            deaths: Vec::new(),
                        }
                    }
                }
            }
            let villagers = mirror
                .view()
                .is_some_and(|v| v.actors.iter().any(|a| a.kind == "base:villager"));
            // 村庄记录取不到就等下一轮，连接问题由生物同步处理。
            let village = if villagers {
                client.fetch_village(mode).await.ok()
            } else {
                None
            };
            // 近期击杀记录取不到（例如旧服务端）时退回本地预测行为，不中断同步。
            let deaths = client.fetch_deaths(mode).await.ok().unwrap_or_default();
            Polled::Wildlife {
                mirror: Box::new(mirror),
                result: Ok(denied),
                village,
                deaths,
            }
        }
    }

    pub(super) async fn apply_wildlife(
        &mut self,
        mirror: WildlifeClient,
        result: anyhow::Result<Vec<ChunkPos>>,
        village: Option<Vec<u8>>,
        deaths: Vec<(u64, u64)>,
    ) {
        self.wildlife = mirror;
        for pos in std::mem::take(&mut self.polls.forgotten) {
            self.wildlife.forget(pos);
        }
        match result {
            Ok(denied) => {
                for pos in denied {
                    self.invalidate_scene(pos);
                }
                // 先送死亡序号，确保客户端在移除生物前拿到最后渲染位姿。
                if !deaths.is_empty() {
                    self.emit(SessionEvent::ActorDeaths(deaths));
                }
                if let Some(view) = self.wildlife.view() {
                    self.emit(SessionEvent::Wildlife(view));
                }
                if let Some(data) = village {
                    self.emit(SessionEvent::Village(data));
                }
            }
            Err(e) => {
                let code = mw_network::RequestError::of(&e);
                if !self.recover_dimension(code).await
                    && !matches!(
                        code,
                        Some(mw_network::RequestError::Busy | mw_network::RequestError::Timeout)
                    )
                {
                    self.enter_reconnect(e.to_string());
                }
            }
        }
    }

    /// 这一轮问哪些区块：身边的每轮都问，远处的每轮轮一批。视距 12 装满时有几千块，
    /// 每轮全问一遍在高延迟下要十几秒，别的同步都得等着。
    fn wildlife_batches(&mut self, all: Vec<ChunkPos>) -> Vec<ChunkPos> {
        let Some(center) = self.player_chunk() else {
            return all;
        };
        let (mut near, far): (Vec<_>, Vec<_>) = all.into_iter().partition(|p| {
            p.x.abs_diff(center.x) <= 2
                && p.y.abs_diff(center.y) <= 1
                && p.z.abs_diff(center.z) <= 2
        });
        let count = far.len().min(64);
        near.extend(far.iter().cycle().skip(self.far_start).take(count));
        self.far_start = (self.far_start + count) % far.len().max(1);
        near
    }
}
