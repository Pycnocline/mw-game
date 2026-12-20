//! 实时服只拆出票据。生物请求体沿用分区服务的 MWA2，环境独立使用 MWE1。

use mw_world::{ChunkPos, CHUNK_SIZE};

pub(super) const LIMIT: usize = 64;
pub(super) const PAGE: usize = 4096;

pub(super) fn chunk([x, y, z]: [i32; 3]) -> ChunkPos {
    let block = CHUNK_SIZE * 1000;
    ChunkPos::new(
        x.div_euclid(block),
        y.div_euclid(block),
        z.div_euclid(block),
    )
}

#[derive(Clone)]
pub(in crate::authority) struct Query {
    pub(super) ticket: [u8; 32],
    /// 空表示独立的环境请求。即使查询零个区块，MWA2 请求体也包含名称表长度和区块数。
    pub(super) body: Vec<u8>,
}
