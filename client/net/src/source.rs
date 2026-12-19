//! 远程联机区块来源：读取内存缓存或返回空气占位，非阻塞通知网络线程拉取最新区块。

use mw_world::{Chunk, ChunkPos, ChunkSource};
use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use tokio::sync::mpsc;

/// 实现 [`ChunkSource`] 的远程区块占位与缓存源。
///
/// `ChunkStreamer` 工作线程调用 [`Self::generate`] 时绝不阻塞等待网络：
/// 命中缓存返回最新远端区块副本，未命中则返回空气占位并向后台工作线程发送非阻塞拉取请求。
pub struct RemoteChunkSource {
    cache: RwLock<HashMap<ChunkPos, Chunk>>,
    req_tx: mpsc::UnboundedSender<ChunkPos>,
}

impl RemoteChunkSource {
    /// 创建远程区块源及其对应的非阻塞请求接收端。
    pub fn pair() -> (Arc<Self>, mpsc::UnboundedReceiver<ChunkPos>) {
        let (req_tx, req_rx) = mpsc::unbounded_channel();
        (
            Arc::new(Self {
                cache: RwLock::new(HashMap::new()),
                req_tx,
            }),
            req_rx,
        )
    }

    /// 更新缓存中的远端权威区块副本，供后续卸载重载时立即命中。
    pub(crate) fn insert_cached(&self, pos: ChunkPos, chunk: &Chunk) {
        if let Ok(mut guard) = self.cache.write() {
            guard.insert(pos, chunk.clone());
        }
    }

    /// 清空已缓存的区块数据。
    pub(crate) fn clear_cache(&self) {
        if let Ok(mut guard) = self.cache.write() {
            guard.clear();
        }
    }
}

impl ChunkSource for RemoteChunkSource {
    fn generate(&self, pos: ChunkPos) -> Chunk {
        let _ = self.req_tx.send(pos);
        self.cache
            .read()
            .ok()
            .and_then(|guard| guard.get(&pos).cloned())
            .unwrap_or_default()
    }
}
