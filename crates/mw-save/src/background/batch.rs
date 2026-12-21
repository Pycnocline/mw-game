//! 交给写盘线程的不可变批次与回执。

use super::dims::{DimAck, DimBatch};
use mw_world::{BlockId, Chunk, ChunkPos};
use std::sync::Arc;

/// 一次提交的全部内容。不含可变引用或锁。`barrier` 不是批次字段：等待落盘由
/// [`Saver::barrier`](super::Saver::barrier) 在调用方完成。
pub struct SaveBatch {
    /// 批次号，回执用它对应。
    pub id: u64,
    /// 写入清单的游戏时间（仅展示）。
    pub time_ms: u64,
    /// 本代世界元数据；`None` 沿用上一代。
    pub meta: Option<(u64, Arc<[u8]>)>,
    /// `(域名, 序号, 已序列化字节)`。
    pub domains: Vec<(String, u64, Arc<[u8]>)>,
    /// `(坐标, 序号, 共享不可变区块)`。
    pub chunks: Vec<(ChunkPos, u64, Arc<Chunk>)>,
    /// 方块编号到存档编号的只增映射表快照。
    pub to_saved: Arc<[BlockId]>,
    /// 显式删除的 `(域名, 序号)`。
    pub removed: Vec<(String, u64)>,
    /// 非主维度的区域、状态域与声明，与主维度同一代提交。
    pub dims: DimBatch,
}

/// 提交成功的回执：列出已落盘的序号，调用方只清序号相符的待提交项。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Committed {
    pub batch: u64,
    pub generation: u64,
    pub meta: Option<u64>,
    pub chunks: Vec<(ChunkPos, u64)>,
    pub domains: Vec<(String, u64)>,
    pub removed: Vec<(String, u64)>,
    pub dims: DimAck,
}

/// 写盘线程对一个批次的答复。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Receipt {
    pub batch: u64,
    pub result: Result<Committed, String>,
}
