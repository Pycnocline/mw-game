//! 装上读到的区块，以及后台下载任务与主循环之间的往来。
use super::fetcher::{Ask, Done};
use super::Worker;
use mw_network::snapshot::Transfer;
use mw_network::sync::View;
use mw_network::RequestError;
use mw_world::{BlockPos, ChunkPos};
use std::sync::atomic::Ordering;

impl Worker {
    pub(super) async fn install(
        &mut self,
        pos: ChunkPos,
        result: anyhow::Result<(Transfer, View)>,
    ) {
        match result {
            Ok((how, view)) => {
                if how != Transfer::Unchanged {
                    self.emit_chunk_updated(pos, &view);
                }
                self.views.insert(pos, view);
            }
            Err(err) => {
                if self.recover_dimension(RequestError::of(&err)).await
                    || self.stop_on_protocol_error(RequestError::of(&err))
                {
                    return;
                }
                if RequestError::of(&err).is_none() {
                    self.reject_chunk(pos, &err);
                }
                self.invalidate_scene(pos);
                self.record_chunk_cooldown(pos, RequestError::of(&err));
            }
        }
    }

    /// 马上重取整块。交给后台，下一条命令不必等它；没有后台任务（测试直接驱动）时原地取。
    pub(super) async fn refetch_now(&mut self, pos: ChunkPos) {
        if self.fetcher.is_some() {
            self.stop_fetching(pos);
            if let Some(fetcher) = &self.fetcher {
                let _ = fetcher.ask.send(Ask::Urgent(pos));
            }
            return;
        }
        self.fetch_chunk(pos, true).await;
        if !self.views.contains_key(&pos) {
            self.collision.insert(pos);
        }
    }

    /// 让后台这个区块在途和排队的结果作废。
    pub(super) fn stop_fetching(&mut self, pos: ChunkPos) {
        if let Some(fetcher) = &self.fetcher {
            self.barriers
                .insert(pos, self.scene_op.load(Ordering::Relaxed));
            let _ = fetcher.ask.send(Ask::Forget(pos));
        }
    }

    /// 装上后台取回来的区块。
    pub(super) async fn install_fetched(&mut self) {
        while self.connected {
            let Some(done) = self.fetcher.as_mut().and_then(|f| f.done.try_recv().ok()) else {
                return;
            };
            self.install_one(done).await;
        }
    }

    pub(super) async fn install_one(&mut self, Done { pos, op, result }: Done) {
        if !self.connected {
            return;
        }
        match result {
            Ok(_) if self.barriers.get(&pos).is_some_and(|&b| op <= b) => {}
            Ok(found) => {
                self.install(pos, Ok(found)).await;
                self.catch_up(pos, true);
            }
            // 加载申请被拒：服务端多半还没收到新位置，后台自己会过一会儿再要。
            Err(err) if op == 0 => {
                let code = RequestError::of(&err);
                if !self.recover_dimension(code).await {
                    self.stop_on_protocol_error(code);
                }
            }
            Err(err) => self.install(pos, Err(err)).await,
        }
    }

    /// 已装好的区块轮着复查，别人的改动靠这个到达。身边的每轮都排。
    pub(super) fn refresh_loaded(&mut self) {
        let Some(fetcher) = &self.fetcher else {
            return;
        };
        let count = self.loaded.len().min(self.rotation());
        let near = self.player_chunk().into_iter().flat_map(|c| {
            [
                [0, 0, 0],
                [0, -1, 0],
                [1, 0, 0],
                [-1, 0, 0],
                [0, 0, 1],
                [0, 0, -1],
            ]
            .map(|[x, y, z]| ChunkPos::new(c.x + x, c.y + y, c.z + z))
        });
        let far = self.loaded.iter().cycle().skip(self.refresh_start);
        for pos in near.chain(far.take(count).copied()) {
            if let Some(view) = self.views.get(&pos) {
                let _ = fetcher.ask.send(Ask::Refresh(pos, Box::new(view.clone())));
            }
        }
        self.refresh_start = (self.refresh_start + count) % self.loaded.len().max(1);
    }

    /// 玩家脚下的区块；还没有可信位姿时为空。
    pub(super) fn player_chunk(&self) -> Option<ChunkPos> {
        let (serial, pose) = *self.presence.pose.as_ref()?.borrow();
        let pose = pose.filter(|_| serial == self.presence.spawn_serial)?;
        let [x, y, z] = pose.feet.map(|v| v.floor() as i32);
        Some(BlockPos::new(x, y, z).chunk())
    }
}
