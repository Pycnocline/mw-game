//! 把存档接到区块生成：存过的区块读存档，没存过的交给生成器。

use crate::store::ChunkStore;
use mw_world::{Chunk, ChunkPos, ChunkSource};
use std::sync::Mutex;

/// 读档优先的区块来源，可直接交给区块流式加载。区块读不出来（文件损坏）时
/// 退回生成器，问题记在存储的 `problems` 里，损坏文件改名保留，不会被覆盖。
pub struct SavedSource<S: ChunkSource, T: ChunkStore> {
    generator: S,
    store: Mutex<T>,
}

impl<S: ChunkSource, T: ChunkStore> SavedSource<S, T> {
    /// `generator` 为回退的生成器，`store` 为存档存储。
    pub fn new(generator: S, store: T) -> Self {
        Self {
            generator,
            store: Mutex::new(store),
        }
    }

    /// 在存储上做一件事，如写入被驱逐的区块或落盘。
    pub fn with_store<R>(&self, f: impl FnOnce(&mut T) -> R) -> R {
        f(&mut self.store.lock().unwrap_or_else(|e| e.into_inner()))
    }
}

impl<S: ChunkSource, T: ChunkStore> ChunkSource for SavedSource<S, T> {
    fn generate(&self, pos: ChunkPos) -> Chunk {
        let saved = self.with_store(|s| s.get(pos));
        match saved {
            Ok(Some(chunk)) => chunk,
            _ => self.generator.generate(pos),
        }
    }
}
