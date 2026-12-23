//! 每个开服实例独占一个有界加载队列。坐标相同的请求共享一次严格读盘和生成。
mod run;

use super::loader::Loader;
use super::*;
use crate::RequestError;
use anyhow::anyhow;
use mw_session::PlayerId;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Mutex;
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::sync::Semaphore;

const MAX_KEYS: usize = 4096;
const MAX_WAITERS: usize = 8192;
/// 装得下一名玩家同时在途的四批新区块和一批复查。
const PLAYER_LIMIT: usize = 5 * crate::sync::MAX_BATCH;

pub(in crate::authority) struct Waiting {
    pub id: u64,
    pub ticket: [u8; 32],
    pub player: PlayerId,
    pub result: oneshot::Sender<Result<()>>,
}

#[derive(Default)]
struct Pending {
    keys: BTreeMap<ChunkPos, Vec<Waiting>>,
    counts: BTreeMap<PlayerId, usize>,
    total: usize,
    next_id: u64,
}

impl Pending {
    fn add(&mut self, pos: ChunkPos, mut w: Waiting) -> Result<(bool, u64)> {
        let first = !self.keys.contains_key(&pos);
        if self.total >= MAX_WAITERS
            || self.counts.get(&w.player).copied().unwrap_or(0) >= PLAYER_LIMIT
            || self.keys.len() >= MAX_KEYS && first
        {
            return Err(RequestError::Busy.into());
        }
        self.next_id = self.next_id.wrapping_add(1).max(1);
        let id = self.next_id;
        w.id = id;
        self.total += 1;
        *self.counts.entry(w.player).or_default() += 1;
        self.keys.entry(pos).or_default().push(w);
        Ok((first, id))
    }
    fn cancel_waiter(&mut self, pos: ChunkPos, id: u64) {
        let Some(list) = self.keys.get_mut(&pos) else {
            return;
        };
        let Some(idx) = list.iter().position(|w| w.id == id) else {
            return;
        };
        let w = list.swap_remove(idx);
        self.total -= 1;
        if let Some(n) = self.counts.get_mut(&w.player) {
            *n -= 1;
            if *n == 0 {
                self.counts.remove(&w.player);
            }
        }
    }
    fn take(&mut self, pos: ChunkPos) -> Vec<Waiting> {
        let waiting = self.keys.remove(&pos).unwrap_or_default();
        self.total -= waiting.len();
        for w in &waiting {
            if let Some(n) = self.counts.get_mut(&w.player) {
                *n -= 1;
                if *n == 0 {
                    self.counts.remove(&w.player);
                }
            }
        }
        waiting
    }
}

struct WaitGuard {
    pending: Arc<Mutex<Pending>>,
    pos: ChunkPos,
    id: u64,
}

impl Drop for WaitGuard {
    fn drop(&mut self) {
        if let Ok(mut pending) = self.pending.lock() {
            pending.cancel_waiter(self.pos, self.id);
        }
    }
}

pub(in crate::authority) struct Work {
    pending: Arc<Mutex<Pending>>,
    pub pos: ChunkPos,
    pub dim: mw_worldgen::dimension::DimensionId,
    /// 发起本次加载的票据：即使首个等待因批超时离开，只要发起方仍具授权仍须完成挂载。
    pub owner: [u8; 32],
}

impl Work {
    pub fn finish(&self, mut send: impl FnMut(Waiting)) {
        let mut pending = self.pending.lock().unwrap();
        for w in pending.take(self.pos) {
            send(w)
        }
    }
    pub fn needed(&self, grants: &AuthorityGrants) -> bool {
        if grants.authorize(&self.owner, self.pos).is_some() {
            return true;
        }
        self.pending
            .lock()
            .unwrap()
            .keys
            .get(&self.pos)
            .is_some_and(|v| {
                v.iter().any(|w| {
                    !w.result.is_closed() && grants.authorize(&w.ticket, self.pos).is_some()
                })
            })
    }
}

pub(super) struct Loads {
    pending: Arc<Mutex<Pending>>,
    permits: Arc<Semaphore>,
    loader: Arc<Loader>,
    /// 等空闲工作线程来领的区块，先到先载。
    waiting: Arc<Mutex<VecDeque<Work>>>,
}

impl Loads {
    pub(super) fn new(dir: PathBuf, budget: ThreadBudget) -> Result<Self> {
        Ok(Self::with_loader(Arc::new(Loader::open(dir)?), budget))
    }

    /// 额外维度共用模拟线程已建好的区块来源。
    pub(super) fn with_loader(loader: Arc<Loader>, budget: ThreadBudget) -> Self {
        Self {
            pending: Arc::default(),
            permits: Arc::new(Semaphore::new(budget.chunks.clamp(1, 64))),
            loader,
            waiting: Arc::default(),
        }
    }
}

impl AuthorityService {
    /// 通过已鉴权的视距需求预取一块，不占用玩家命令号。完成后才允许拉取场景。
    pub async fn prepare_chunk(&self, ticket: [u8; 32], p: ChunkPos) -> Result<()> {
        self.prepare_chunk_in(ticket, mw_worldgen::dimension::DimensionId::main(), p)
            .await
    }

    /// 预取维度 `dim` 里的一块。`dim` 须是已挂载的维度。
    pub(super) async fn prepare_chunk_in(
        &self,
        ticket: [u8; 32],
        dim: mw_worldgen::dimension::DimensionId,
        p: ChunkPos,
    ) -> Result<()> {
        let (player, _) = self
            .grants
            .authorize(&ticket, p)
            .ok_or(RequestError::Rejected)?;
        let (pubs, loads) = if dim.is_main() {
            (&self.publications, self.loads.as_ref())
        } else {
            let extra = self.extra.get(&dim).ok_or(RequestError::Rejected)?;
            (&extra.0, extra.1.as_ref())
        };
        let loads = match loads {
            Some(v) => v,
            None => {
                ensure!(pubs.read().unwrap().contains_key(&p), "unknown spawn chunk");
                return Ok(());
            }
        };
        let (result, rx) = oneshot::channel();
        let (first, waiter_id) = {
            let mut pending = loads.pending.lock().unwrap();
            if pubs
                .read()
                .map_err(|_| anyhow!("publications unavailable"))?
                .contains_key(&p)
            {
                return Ok(());
            }
            pending.add(
                p,
                Waiting {
                    id: 0,
                    player,
                    ticket,
                    result,
                },
            )?
        };
        let _guard = WaitGuard {
            pending: loads.pending.clone(),
            pos: p,
            id: waiter_id,
        };
        if first {
            let work = Work {
                pending: loads.pending.clone(),
                pos: p,
                dim,
                owner: ticket,
            };
            loads.enqueue(work, self.queue.clone(), self.grants.clone());
        }
        rx.await.context("authority stopped")??;
        self.grants
            .authorize(&ticket, p)
            .ok_or(RequestError::Rejected)?;
        Ok(())
    }

    pub(crate) async fn respond_interest(
        &self,
        reader: &mut (impl AsyncRead + Unpin),
    ) -> Result<Vec<u8>> {
        let mut ticket = [0; 32];
        reader.read_exact(&mut ticket).await?;
        let scope = crate::dimension::DimScope::read(reader).await?;
        let p = ChunkPos::new(
            reader.read_i32_le().await?,
            reader.read_i32_le().await?,
            reader.read_i32_le().await?,
        );
        ensure!(reader.read(&mut [0]).await? == 0, "trailing request data");
        let (player, _) = self
            .grants
            .authorize_any(&ticket)
            .ok_or(RequestError::Rejected)?;
        self.dims
            .admit(player, &scope)
            .map_err(|rejection| anyhow::Error::from(rejection.status()))?;
        self.prepare_chunk_in(ticket, scope.dim, p).await?;
        Ok(vec![1])
    }
}

#[cfg(test)]
mod tests;
