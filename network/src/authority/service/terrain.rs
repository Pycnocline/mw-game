//! 每个开服实例独占一个有界加载队列。坐标相同的请求共享一次严格读盘和生成。
use super::loader::Loader;
use super::*;
use crate::authority::state::Mount;
use crate::RequestError;
use anyhow::anyhow;
use mw_session::PlayerId;
use std::path::PathBuf;
use std::sync::Mutex;
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::sync::Semaphore;

const MAX_KEYS: usize = 4096;
const MAX_WAITERS: usize = 8192;
/// 装得下一名玩家同时在途的四批新区块和一批复查。
const PLAYER_LIMIT: usize = 5 * crate::sync::MAX_BATCH;

pub(in crate::authority) struct Waiting {
    pub ticket: [u8; 32],
    pub player: PlayerId,
    pub result: oneshot::Sender<Result<()>>,
}

#[derive(Default)]
struct Pending {
    keys: BTreeMap<ChunkPos, Vec<Waiting>>,
    counts: BTreeMap<PlayerId, usize>,
    total: usize,
}

impl Pending {
    fn add(&mut self, pos: ChunkPos, w: Waiting) -> Result<bool> {
        if self.total >= MAX_WAITERS
            || self.counts.get(&w.player).copied().unwrap_or(0) >= PLAYER_LIMIT
            || self.keys.len() >= MAX_KEYS && !self.keys.contains_key(&pos)
        {
            return Err(RequestError::Busy.into());
        }
        self.total += 1;
        *self.counts.entry(w.player).or_default() += 1;
        let list = self.keys.entry(pos).or_default();
        list.push(w);
        Ok(list.len() == 1)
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

pub(in crate::authority) struct Work {
    pending: Arc<Mutex<Pending>>,
    pub pos: ChunkPos,
    pub dim: mw_worldgen::dimension::DimensionId,
}

impl Work {
    pub fn finish(&self, mut send: impl FnMut(Waiting)) {
        let mut pending = self.pending.lock().unwrap();
        for w in pending.take(self.pos) {
            send(w)
        }
    }
    pub fn needed(&self, grants: &AuthorityGrants) -> bool {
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
        let first = {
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
                    player,
                    ticket,
                    result,
                },
            )?
        };
        if first {
            let work = Work {
                pending: loads.pending.clone(),
                pos: p,
                dim,
            };
            let permits = loads.permits.clone();
            let loader = loads.loader.clone();
            let queue = self.queue.clone();
            let grants = self.grants.clone();
            tokio::spawn(async move {
                let Ok(_permit) = permits.acquire().await else {
                    return;
                };
                if !work.needed(&grants) {
                    work.finish(|w| {
                        let _ = w.result.send(Err(RequestError::Rejected.into()));
                    });
                    return;
                }
                let loaded = tokio::task::spawn_blocking(move || loader.load(p))
                    .await
                    .context("terrain worker stopped")
                    .and_then(|r| r);
                let request = SimRequest::Mount(Box::new(Mount { work, loaded }));
                // 结果数量受待加载键和工作线程上限约束，使用控制队列保证完成通知不会丢失。
                queue.control(request);
            });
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

#[test]
fn one_load_per_key_bounds_waiters_and_releases_slots() {
    let mut pending = Pending::default();
    let p = ChunkPos::new(1, 2, 3);
    let wait = |id| Waiting {
        player: PlayerId(id),
        ticket: [1; 32],
        result: oneshot::channel().0,
    };
    assert!(pending.add(p, wait(1)).unwrap());
    for _ in 1..PLAYER_LIMIT {
        assert!(!pending.add(p, wait(1)).unwrap());
    }
    assert!(pending.add(p, wait(1)).is_err());
    assert!(!pending.add(p, wait(2)).unwrap());
    assert_eq!(pending.take(p).len(), PLAYER_LIMIT + 1);
    assert!(pending.counts.is_empty());
    assert_eq!(pending.total, 0);
    assert!(pending.add(p, wait(1)).unwrap());
}
