//! 在既有运行时和加密会话上并行拉取生物。每次只允许一个请求持有镜像，
//! 不等待慢回复，不因对端未启用生物服务而断开命令或地形连接。

use super::{Worker, SYNC_INTERVAL};
use crate::actors::ActorFeed;
use crate::{ActorNameTable, ActorSnapshot, ActorStatus, RemoteConfig};
use mw_network::authority::LiveClient;
use mw_network::dimension::DimScope;
use mw_network::sync::{sync_partition_scoped, PartClient, PartReport};
use mw_network::RequestError;
use mw_world::ChunkPos;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::time::{Duration, Instant};
use tokio::task::JoinHandle;

enum Failure {
    Retry(String),
    Reset(String),
    /// 权威端判定请求的 `dim_epoch` 已过期（状态 7），请求没有生效。
    Stale(String),
}

/// 回复连同发出时的维度作用域：回复到达时作用域已变，说明它属于旧维度，整个丢弃。
type Reply = (PartClient, DimScope, Result<PartReport, Failure>);

pub(super) struct Actors {
    max_chunks: usize,
    local_kinds: ActorNameTable,
    feed: ActorFeed,
    client: Option<PartClient>,
    request: Option<JoinHandle<Reply>>,
    /// 请求在途时曾经离开的区块。即使立刻回来，也要先丢弃旧回复与分页。
    left: BTreeSet<ChunkPos>,
    status: BTreeMap<ChunkPos, ActorStatus>,
    interest: BTreeSet<ChunkPos>,
    round: VecDeque<ChunkPos>,
    first: usize,
    retry: bool,
    next: Instant,
}

impl Worker {
    pub(super) fn reset_actors(&mut self) {
        if let Some(actors) = &mut self.actors {
            actors.reset(None);
        }
    }
}

impl Actors {
    pub(super) fn new(
        max_chunks: usize,
        local_kinds: ActorNameTable,
        chunks: Vec<ChunkPos>,
        feed: ActorFeed,
    ) -> Self {
        feed.publish(Some(ActorSnapshot::default()));
        Self {
            client: Some(PartClient::new(&local_kinds)),
            max_chunks,
            local_kinds,
            feed,
            request: None,
            left: BTreeSet::new(),
            status: BTreeMap::new(),
            interest: chunks.into_iter().collect(),
            round: VecDeque::new(),
            first: 0,
            retry: false,
            next: Instant::now(),
        }
    }

    fn reset(&mut self, error: Option<String>) {
        if let Some(task) = self.request.take() {
            task.abort();
        }
        self.client = Some(PartClient::new(&self.local_kinds));
        self.status.clear();
        self.round.clear();
        self.left.clear();
        self.retry = false;
        self.first = 0;
        self.next = Instant::now();
        if error.is_some() {
            self.next += Duration::from_secs(2);
        }
        self.feed.publish(Some(ActorSnapshot {
            error,
            ..Default::default()
        }));
    }

    pub(super) fn set_chunks(&mut self, chunks: Vec<ChunkPos>) {
        let wanted = chunks.into_iter().collect::<BTreeSet<_>>();
        if self.interest == wanted {
            return;
        }
        let mut removed = false;
        for &pos in self.interest.difference(&wanted) {
            removed = true;
            self.status.remove(&pos);
            if let Some(client) = &mut self.client {
                client.leave(pos);
            } else {
                self.left.insert(pos);
            }
        }
        self.round.retain(|p| wanted.contains(p));
        if removed {
            if let Some(current) = self.feed.latest() {
                let mut visible = (*current).clone();
                visible.actors.retain(|(_, a)| wanted.contains(&a.chunk));
                visible.chunks.clone_from(&self.status);
                self.feed.publish(Some(visible));
            }
        }
        self.interest = wanted;
        if self.feed.latest().is_none_or(|s| s.error.is_none()) {
            self.next = Instant::now();
        }
    }

    /// 每轮完整覆盖当前视野后才允许重试。轮转首区块，避免总是由同一个大快照用完预算。
    fn batch(&mut self) -> Vec<ChunkPos> {
        if self.round.is_empty() {
            if self.interest.is_empty() || Instant::now() < self.next {
                return Vec::new();
            }
            self.round.extend(self.interest.iter().copied());
            self.first %= self.round.len();
            self.round.rotate_left(self.first);
            self.first += 1;
            self.retry = false;
        }
        self.round
            .drain(..self.round.len().min(self.max_chunks))
            .collect()
    }

    fn install(&mut self, client: PartClient, report: PartReport) {
        // more 同时覆盖续页、截断的增量和 Restart，具体游标由 PartClient 维护。
        for (status, chunks) in [
            (ActorStatus::Complete, report.current),
            (ActorStatus::Partial, report.more),
            (ActorStatus::Deferred, report.deferred),
            (ActorStatus::NoAccess, report.no_access),
        ] {
            for pos in chunks {
                if self.left.contains(&pos) {
                    continue;
                }
                self.retry |= matches!(status, ActorStatus::Partial | ActorStatus::Deferred);
                self.status.insert(pos, status);
            }
        }
        if self.round.is_empty() && !self.retry {
            self.next = Instant::now() + SYNC_INTERVAL;
        }
        self.publish(client, None);
    }

    fn publish(&mut self, mut client: PartClient, error: Option<String>) {
        for pos in std::mem::take(&mut self.left) {
            client.leave(pos);
        }
        // 镜像保留远端槽号，后续名称表补齐后可以再次尝试映射。仅在交给宿主的副本上换成本地句柄。
        let visible = || {
            client.mirror().iter().filter_map(|(&id, &actor)| {
                let mut local = actor;
                local.kind_slot = client.local_kind(actor.kind_slot)?;
                Some((id, local))
            })
        };
        if self.feed.latest().is_none_or(|s| {
            s.error != error || s.chunks != self.status || !s.actors.iter().copied().eq(visible())
        }) {
            self.feed.publish(Some(ActorSnapshot {
                actors: visible().collect(),
                chunks: self.status.clone(),
                error,
            }));
        }
        self.client = Some(client);
    }

    /// 在地形请求之前调用：收取已完成的生物回复并发起下一批，不等待网络。
    /// 返回 `true` 表示权威端报告了代次过期，调用方须取回新作用域（`recover_dimension`）。
    pub(super) async fn tick(&mut self, live: &LiveClient, cfg: &RemoteConfig) -> bool {
        if self
            .request
            .as_ref()
            .is_some_and(|task| !task.is_finished())
        {
            return false;
        }
        let mut stale = false;
        if let Some(task) = self.request.take() {
            match task.await {
                // 迟到的旧维度回复：镜像已被它改动，整体重建，绝不安装。
                Ok((_, sent, _)) if live.ensure_current(&sent).is_err() => self.reset(None),
                Ok((client, _, Ok(report))) => self.install(client, report),
                Ok((_, _, Err(Failure::Stale(e)))) => {
                    stale = true;
                    self.reset(Some(e));
                }
                Ok((client, _, Err(Failure::Retry(e)))) => {
                    // 过载或超时不会撤销权限，保留已安装版本和在途分页，退避后再试。
                    self.round.clear();
                    self.next = Instant::now() + Duration::from_secs(2);
                    self.publish(client, Some(e));
                }
                Ok((_, _, Err(Failure::Reset(e)))) => self.reset(Some(e)),
                Err(e) => self.reset(Some(e.to_string())),
            }
        }
        if stale {
            return true;
        }
        let batch = self.batch();
        if batch.is_empty() {
            return false;
        }
        let mut client = self.client.take().expect("idle actor client");
        let session = live.session();
        let (mode, ticket) = (cfg.mode, cfg.ticket);
        let scope = live.scope();
        self.request = Some(tokio::spawn(async move {
            let result = sync_partition_scoped(&session, mode, ticket, &scope, &mut client, &batch)
                .await
                .map(|(_, report)| report)
                .map_err(|e| match RequestError::of(&e) {
                    Some(RequestError::StaleDimension) => Failure::Stale(e.to_string()),
                    Some(code) if code.is_retryable() => Failure::Retry(e.to_string()),
                    _ => Failure::Reset(e.to_string()),
                });
            (client, scope, result)
        }));
        false
    }
}

impl Drop for Actors {
    fn drop(&mut self) {
        if let Some(task) = self.request.take() {
            task.abort();
        }
        self.feed.publish(None);
    }
}

#[cfg(test)]
mod tests;
