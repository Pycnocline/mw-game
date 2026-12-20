//! 状态域 `base:terrain` v1 的编码，与旧服务端 `TerrainSystem` 逐字节一致。
//!
//! 布局（小端）：`u64 放置计数`、`u32 名称数`＋各名称、`u32 区块数`，每个区块
//! `u32 x, u32 y, u32 z, u32 非空气格数`＋各格 `u32 区块内下标, u32 方块编号`。
//! 区块按坐标升序，格按下标升序。区块修订不入编码，读档后从 0 开始。

use mw_runtime::{Reader, Writer};
use mw_world::{BlockId, Chunk, ChunkPos, LocalPos, CHUNK_SIZE};
use std::collections::BTreeMap;

/// 状态域版本号。
pub const STATE_VERSION: u32 = 1;

/// v1 状态的内存形式。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TerrainV1 {
    /// 累计放置次数。
    pub placements: u64,
    /// 方块名称表，下标即方块编号。
    pub names: Vec<String>,
    /// 驻留区块。
    pub chunks: BTreeMap<ChunkPos, Chunk>,
}

/// 编码为 v1 字节。
pub fn encode_v1(state: &TerrainV1) -> Vec<u8> {
    let mut w = Writer::new();
    w.u64(state.placements);
    w.u32(state.names.len() as u32);
    for name in &state.names {
        w.str(name);
    }
    w.u32(state.chunks.len() as u32);
    for (pos, chunk) in &state.chunks {
        w.u32(pos.x as u32).u32(pos.y as u32).u32(pos.z as u32);
        let edits: Vec<(u16, u32)> = chunk
            .iter()
            .filter_map(|(at, id)| (id.0 != 0).then_some((at.index() as u16, id.0)))
            .collect();
        w.u32(edits.len() as u32);
        for (idx, block) in edits {
            w.u32(u32::from(idx)).u32(block);
        }
    }
    w.finish()
}

/// 从 v1 字节还原，越界下标、越界方块与多余字节都返回说明。
pub fn decode_v1(bytes: &[u8]) -> Result<TerrainV1, String> {
    let mut r = Reader::new(bytes);
    let placements = r.u64()?;
    let name_len = r.u32()? as usize;
    let mut names = Vec::with_capacity(name_len.min(1024));
    for _ in 0..name_len {
        names.push(r.str()?.to_owned());
    }
    let chunk_count = r.u32()? as usize;
    let mut chunks = BTreeMap::new();
    for _ in 0..chunk_count {
        let pos = ChunkPos::new(r.u32()? as i32, r.u32()? as i32, r.u32()? as i32);
        let edit_count = r.u32()? as usize;
        let mut chunk = Chunk::default();
        for _ in 0..edit_count {
            let idx = r.u32()?;
            let block = r.u32()?;
            if idx >= (CHUNK_SIZE * CHUNK_SIZE * CHUNK_SIZE) as u32 {
                return Err("区块局部下标越界".into());
            }
            if block as usize >= names.len() {
                return Err("方块槽位越界".into());
            }
            chunk.set(LocalPos::from_index(idx as usize), BlockId(block));
        }
        chunks.insert(pos, chunk);
    }
    if !r.is_empty() {
        return Err("地形存档存在多余字节".into());
    }
    Ok(TerrainV1 {
        placements,
        names,
        chunks,
    })
}
