//! 远程联机区块来源：异步请求授权场景，权威快照由主线程安装。

use mw_network::authority::FarLand;
use mw_world::{Chunk, ChunkPos, ChunkSource, WaterTones};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, RwLock};
use tokio::sync::mpsc;

/// 实现 [`ChunkSource`] 的远程区块请求与缓存源。
///
/// 区块流只使用异步接口。权威快照经主线程按序安装，不让旧缓存或占位块参与碰撞。
pub struct RemoteChunkSource {
    cache: RwLock<HashMap<ChunkPos, Chunk>>,
    tones: RwLock<HashMap<ChunkPos, WaterTones>>,
    req_tx: mpsc::UnboundedSender<ChunkPos>,
    /// 服务端开放的水平半径（区块），0 表示还不知道。
    radius: AtomicU8,
    /// 服务端给的远景种子。
    land: RwLock<Option<FarLand>>,
}

impl RemoteChunkSource {
    /// 创建远程区块源及其对应的非阻塞请求接收端。
    pub fn pair() -> (Arc<Self>, mpsc::UnboundedReceiver<ChunkPos>) {
        let (req_tx, req_rx) = mpsc::unbounded_channel();
        (
            Arc::new(Self {
                cache: RwLock::new(HashMap::new()),
                tones: RwLock::new(HashMap::new()),
                req_tx,
                radius: AtomicU8::new(0),
                land: RwLock::new(None),
            }),
            req_rx,
        )
    }

    pub(crate) fn set_open_radius(&self, radius: u8) {
        self.radius.store(radius, Ordering::Relaxed);
    }

    /// 服务端开放的水平半径；还没收到出生回复时为 `None`。
    pub(crate) fn open_radius(&self) -> Option<i32> {
        match self.radius.load(Ordering::Relaxed) {
            0 => None,
            n => Some(i32::from(n)),
        }
    }

    pub(crate) fn set_land(&self, land: Option<FarLand>) {
        if let Ok(mut guard) = self.land.write() {
            *guard = land;
        }
    }

    pub(crate) fn land(&self) -> Option<FarLand> {
        *self.land.read().ok()?
    }

    /// 更新缓存中的远端权威区块副本，供后续卸载重载时立即命中。
    pub(crate) fn insert_cached(&self, pos: ChunkPos, chunk: &Chunk) {
        if let Ok(mut guard) = self.cache.write() {
            guard.insert(pos, chunk.clone());
        }
    }

    /// 记下服务端随区块给的水色；`None` 表示原色。
    pub(crate) fn set_water_tones(&self, pos: ChunkPos, tones: Option<WaterTones>) {
        if let Ok(mut guard) = self.tones.write() {
            match tones {
                Some(t) => guard.insert(pos, t),
                None => guard.remove(&pos),
            };
        }
    }

    pub(crate) fn remove_cached(&self, pos: ChunkPos) -> bool {
        self.cache
            .write()
            .is_ok_and(|mut guard| guard.remove(&pos).is_some())
    }

    /// 清空已缓存的区块数据。
    pub(crate) fn clear_cache(&self) {
        if let Ok(mut guard) = self.cache.write() {
            guard.clear();
        }
        if let Ok(mut guard) = self.tones.write() {
            guard.clear();
        }
    }
}

impl ChunkSource for RemoteChunkSource {
    fn deferred(&self) -> bool {
        true
    }

    fn water_tones(&self, pos: ChunkPos) -> Option<WaterTones> {
        self.tones.read().ok()?.get(&pos).copied()
    }

    fn try_generate(&self, pos: ChunkPos) -> Option<Chunk> {
        let _ = self.req_tx.send(pos);
        None
    }

    fn generate(&self, pos: ChunkPos) -> Chunk {
        let _ = self.req_tx.send(pos);
        self.cache
            .read()
            .ok()
            .and_then(|guard| guard.get(&pos).cloned())
            .unwrap_or_default()
    }
}
