//! 工作线程成批领走待载区块，一批只开一次存档。
//! 开一次要重读元数据、重建方块编号对照，比生成一块地形慢十来倍。
use super::super::loader::Loader;
use super::{Loads, Work};
use crate::authority::queue::Queue;
use crate::authority::state::{Mount, SimRequest};
use crate::authority::AuthorityGrants;
use crate::RequestError;
use anyhow::{anyhow, Result};
use mw_save::DirStore;
use mw_world::{Chunk, ChunkPos};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Arc;

/// 一批最多领几块。先领走再开存档：领走的区块都还没驻留，没人能改它们，
/// 所以这一批读到的就是最新存下的样子。一批只占住工作线程几毫秒，轮得到别人。
const RUN: usize = 32;

impl Loads {
    /// 排进待载队列，并叫一个工作线程来领。
    pub(super) fn enqueue(&self, work: Work, queue: Arc<Queue>, grants: AuthorityGrants) {
        self.waiting.lock().unwrap().push_back(work);
        let (permits, waiting) = (self.permits.clone(), self.waiting.clone());
        let loader = self.loader.clone();
        tokio::spawn(async move {
            let Ok(_permit) = permits.acquire_owned().await else {
                return;
            };
            let run: Vec<Work> = {
                let mut waiting = waiting.lock().unwrap();
                let n = waiting.len().min(RUN);
                waiting.drain(..n).collect()
            };
            // 前一个工作线程可能已把这块一起领走。
            if run.is_empty() {
                return;
            }
            let _ = tokio::task::spawn_blocking(move || {
                let mut source = Source::new(&loader);
                for work in run {
                    if !work.needed(&grants) {
                        work.finish(|w| {
                            let _ = w.result.send(Err(RequestError::Rejected.into()));
                        });
                        continue;
                    }
                    let loaded = source.load(work.pos);
                    queue.terrain(SimRequest::Mount(Box::new(Mount { work, loaded })));
                }
            })
            .await;
        });
    }
}

/// 一批共用的存档。出过错就丢掉重开，不让一块的问题连累后面的。
struct Source<'a> {
    loader: &'a Loader,
    store: Option<DirStore>,
}

impl<'a> Source<'a> {
    fn new(loader: &'a Loader) -> Self {
        Self {
            loader,
            store: None,
        }
    }

    fn load(&mut self, pos: ChunkPos) -> Result<Chunk> {
        let reused = self.store.is_some();
        match self.attempt(pos) {
            // 存档可能在这一批中途换了代，旧的读不出，重开再读一次。
            Err(_) if reused => self.attempt(pos),
            done => done,
        }
    }

    fn attempt(&mut self, pos: ChunkPos) -> Result<Chunk> {
        let mut store = match self.store.take() {
            Some(store) => store,
            None => self.loader.open_store()?,
        };
        let chunk = catch_unwind(AssertUnwindSafe(|| self.loader.load_in(&mut store, pos)))
            .map_err(|_| anyhow!("terrain worker stopped"))??;
        self.store = Some(store);
        self.loader.tones(pos);
        Ok(chunk)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shared_store_gives_the_same_chunks_and_reopens_after_a_failure() {
        let tmp = tempfile::tempdir().unwrap();
        let (dir, away) = (tmp.path().join("world"), tmp.path().join("away"));
        let [x, y, z] = crate::authority::create_world(&dir, 7).unwrap();
        let home = mw_world::BlockPos::new(x as i32, y as i32, z as i32).chunk();
        let loader = Loader::open(dir.clone()).unwrap();
        let mut source = Source::new(&loader);
        let around = (-2..=2).map(|d| ChunkPos::new(home.x + d, home.y - d, home.z));
        for pos in around {
            let (shared, alone) = (source.load(pos).unwrap(), loader.load(pos).unwrap());
            assert!(shared.iter().eq(alone.iter()), "{pos:?}");
        }
        assert!(source.store.is_some(), "一批里没有共用存档");

        source.store = None;
        std::fs::rename(&dir, &away).unwrap();
        assert!(source.load(home).is_err());
        assert!(source.store.is_none(), "出错的存档还留着");
        std::fs::rename(&away, &dir).unwrap();
        source.load(home).unwrap();
    }
}
