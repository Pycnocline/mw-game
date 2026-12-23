//! 未提交脏区块表：带单调序号，读写两侧共享。

use mw_world::{Chunk, ChunkPos};
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

struct Entry {
    seq: u64,
    chunk: Arc<Chunk>,
    bytes: usize,
}

#[derive(Default)]
struct Inner {
    map: BTreeMap<ChunkPos, Entry>,
    bytes: usize,
    next_seq: u64,
}

/// 全部未提交脏区块的唯一事实来源。克隆得到同一张表的句柄。
///
/// 无论卸载还是周期存档，都先写入这里；提交成功后只在序号相符时删除，
/// 在途期间被重访改成更高序号的新版本因此不会丢。
#[derive(Clone, Default)]
pub struct Pending(Arc<RwLock<Inner>>);

impl Pending {
    /// 空的待提交表。
    pub fn new() -> Self {
        Self::default()
    }

    fn read(&self) -> std::sync::RwLockReadGuard<'_, Inner> {
        self.0.read().unwrap_or_else(|e| e.into_inner())
    }

    fn write(&self) -> std::sync::RwLockWriteGuard<'_, Inner> {
        self.0.write().unwrap_or_else(|e| e.into_inner())
    }

    /// 记入（或覆盖）一个脏区块，返回新序号。
    pub fn insert(&self, pos: ChunkPos, chunk: Arc<Chunk>) -> u64 {
        let mut g = self.write();
        g.next_seq += 1;
        let seq = g.next_seq;
        let bytes = chunk.heap_bytes();
        g.bytes += bytes;
        if let Some(old) = g.map.insert(pos, Entry { seq, chunk, bytes }) {
            g.bytes -= old.bytes;
        }
        seq
    }

    /// 读一个未提交区块。
    pub fn get(&self, pos: ChunkPos) -> Option<Arc<Chunk>> {
        self.read().map.get(&pos).map(|e| Arc::clone(&e.chunk))
    }

    /// 全部未提交项的快照：`(坐标, 序号, 区块)`。
    pub fn snapshot(&self) -> Vec<(ChunkPos, u64, Arc<Chunk>)> {
        self.read()
            .map
            .iter()
            .map(|(p, e)| (*p, e.seq, Arc::clone(&e.chunk)))
            .collect()
    }

    /// 已提交回执到达：序号相符才删除，返回删除个数。
    pub fn ack(&self, done: &[(ChunkPos, u64)]) -> usize {
        let mut g = self.write();
        let mut n = 0;
        for (pos, seq) in done {
            if g.map.get(pos).is_some_and(|e| e.seq == *seq) {
                if let Some(e) = g.map.remove(pos) {
                    g.bytes -= e.bytes;
                    n += 1;
                }
            }
        }
        n
    }

    /// 未提交的区块条数。
    pub fn len(&self) -> usize {
        self.read().map.len()
    }

    /// 没有未提交的区块时为真。
    pub fn is_empty(&self) -> bool {
        self.read().map.is_empty()
    }

    /// 估算占用字节。
    pub fn bytes(&self) -> usize {
        self.read().bytes
    }
}
