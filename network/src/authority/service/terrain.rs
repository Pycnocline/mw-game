//! 每个开服实例独占一个有界加载队列。坐标相同的请求共享一次严格读盘和生成。
use super::*;
use crate::authority::state::Mount;
use crate::RequestError;
use anyhow::anyhow;
use mw_save::DirStore;
use mw_session::PlayerId;
use mw_world::{BlockId, BlockRegistry, Chunk, Registry};
use mw_worldgen::versioning::{read_pin, GeneratorCatalog, DEFAULT_PRESET};
use mw_worldgen::{decode_overrides, restore_world, Palette, SerialDispatch, WorldGen};
use std::sync::Mutex;
use tokio::sync::Semaphore;

const MAX_KEYS: usize = 1024;
const MAX_WAITERS: usize = 8192;
const PLAYER_LIMIT: usize = 128;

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

struct Loader {
    dir: PathBuf,
    registry: Registry,
    generator: WorldGen,
    remap: Vec<BlockId>,
}

impl Loader {
    fn open(dir: PathBuf) -> Result<Self> {
        let meta = mw_save::read_world_meta(&dir)?;
        crate::save_read::validate_save_metadata(&dir, &meta)?;
        let registry =
            crate::save_read::block_registry(meta.names.names().iter().map(String::as_str))?;
        let mut original = Registry::new();
        let palette = Palette::register(&mut original).map_err(anyhow::Error::msg)?;
        let mut remap = Vec::new();
        for i in 0..original.len() {
            let name = &original
                .def(BlockId(i as u32))
                .context("missing generator block")?
                .name;
            remap.push(
                registry
                    .lookup(name)
                    .with_context(|| format!("generator block unavailable: {name}"))?,
            );
        }
        let overrides = meta
            .records
            .get("overrides")
            .map(|v| decode_overrides(v).context("invalid world overrides"))
            .transpose()?
            .unwrap_or_default();
        let pin = read_pin(&meta.records).map_err(anyhow::Error::msg)?;
        let mut catalog = GeneratorCatalog::new();
        catalog
            .register(1, move |seed, preset| {
                if preset != DEFAULT_PRESET {
                    return Err(format!("unsupported preset {preset}"));
                }
                Ok(restore_world(seed, palette.clone(), overrides.clone()))
            })
            .map_err(anyhow::Error::msg)?;
        let generator = catalog
            .create(&pin, meta.seed)
            .map_err(anyhow::Error::msg)?;
        Ok(Self {
            dir,
            registry,
            generator,
            remap,
        })
    }
    fn load(&self, p: ChunkPos) -> Result<Chunk> {
        let store = DirStore::open_readonly(&self.dir, &self.registry)?;
        ensure!(store.problems().is_empty(), "ambiguous save generation");
        if let Some(chunk) = store.read_checked(p)? {
            return Ok(chunk);
        }
        let generated = self
            .generator
            .chunks_with(&[p], &SerialDispatch)
            .pop()
            .context("no terrain result")?;
        let mut out = Chunk::default();
        for (at, id) in generated.iter() {
            out.set(
                at,
                *self
                    .remap
                    .get(id.0 as usize)
                    .context("unknown generator block")?,
            );
        }
        Ok(out)
    }
}

pub(in crate::authority) struct Work {
    pending: Arc<Mutex<Pending>>,
    pub pos: ChunkPos,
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
        Ok(Self {
            pending: Arc::default(),
            permits: Arc::new(Semaphore::new(budget.chunks.clamp(1, 64))),
            loader: Arc::new(Loader::open(dir)?),
        })
    }
}

impl AuthorityService {
    /// 通过已鉴权的视距需求预取一块，不占用玩家命令号。完成后才允许拉取场景。
    pub async fn prepare_chunk(&self, ticket: [u8; 32], p: ChunkPos) -> Result<()> {
        let (player, _) = self
            .grants
            .authorize(&ticket, p)
            .ok_or(RequestError::Rejected)?;
        let loads = match &self.loads {
            Some(v) => v,
            None => {
                ensure!(
                    self.publications.read().unwrap().contains_key(&p),
                    "unknown spawn chunk"
                );
                return Ok(());
            }
        };
        let (result, rx) = oneshot::channel();
        let first = {
            let mut pending = loads.pending.lock().unwrap();
            if self
                .publications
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
        self.prepare_chunk(ticket, p).await?;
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
