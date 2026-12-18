//! 区块的字节编码：按下标顺序的游程，每段 `长度 u16 + 方块编号 u32`，小端。

use crate::error::SaveError;
use mw_world::{BlockId, Chunk, IdRemap, LocalPos, CHUNK_VOLUME};

/// 编码一个区块。`to_saved` 把当前注册表的编号换成存档名称表里的编号。
pub fn encode_chunk(chunk: &Chunk, to_saved: &dyn Fn(BlockId) -> BlockId) -> Vec<u8> {
    let mut out = Vec::new();
    let mut run: Option<(BlockId, u16)> = None;
    let flush = |out: &mut Vec<u8>, r: (BlockId, u16)| {
        out.extend_from_slice(&r.1.to_le_bytes());
        out.extend_from_slice(&r.0 .0.to_le_bytes());
    };
    for (_, id) in chunk.iter() {
        let id = to_saved(id);
        run = match run {
            Some((b, n)) if b == id && n < u16::MAX => Some((b, n + 1)),
            Some(r) => {
                flush(&mut out, r);
                Some((id, 1))
            }
            None => Some((id, 1)),
        };
    }
    if let Some(r) = run {
        flush(&mut out, r);
    }
    out
}

/// 解码。`remap` 把存档里的编号换成当前注册表的编号。
pub fn decode_chunk(bytes: &[u8], remap: &IdRemap) -> Result<Chunk, SaveError> {
    if bytes.len() % 6 != 0 || bytes.is_empty() {
        return Err(SaveError::Corrupt("区块数据长度不对".into()));
    }
    let mut cells = Vec::with_capacity(CHUNK_VOLUME);
    for run in bytes.chunks_exact(6) {
        let n = u16::from_le_bytes([run[0], run[1]]) as usize;
        let id = BlockId(u32::from_le_bytes([run[2], run[3], run[4], run[5]]));
        if n == 0 || cells.len() + n > CHUNK_VOLUME {
            return Err(SaveError::Corrupt("区块游程越界".into()));
        }
        cells.resize(cells.len() + n, remap.apply(id));
    }
    if cells.len() != CHUNK_VOLUME {
        return Err(SaveError::Corrupt("区块格数不足".into()));
    }
    let mut chunk = Chunk::filled(cells[0]);
    for (i, id) in cells.into_iter().enumerate() {
        chunk.set(LocalPos::from_index(i), id);
    }
    Ok(chunk)
}
