//! 命令回执及其定长字节格式。

use anyhow::{Context, Result};
use mw_world::ChunkPos;

/// 实时权威服务端提交命令后返回的幂等回执。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommandReceipt {
    /// 命令作用的目标区块坐标。
    pub chunk: ChunkPos,
    /// 命令生效时的地形系统修订号。
    pub revision: u64,
    /// 命令生效后的累计放置次数。
    pub placements: u64,
}

impl CommandReceipt {
    /// 编码为 28 字节规范小端序列。
    pub fn encode(self) -> [u8; 28] {
        let mut out = [0u8; 28];
        out[0..4].copy_from_slice(&self.chunk.x.to_le_bytes());
        out[4..8].copy_from_slice(&self.chunk.y.to_le_bytes());
        out[8..12].copy_from_slice(&self.chunk.z.to_le_bytes());
        out[12..20].copy_from_slice(&self.revision.to_le_bytes());
        out[20..28].copy_from_slice(&self.placements.to_le_bytes());
        out
    }

    /// 从 28 字节小端序列解码回执。
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        let raw: &[u8; 28] = bytes.try_into().context("invalid command receipt length")?;
        let chunk = ChunkPos::new(
            i32::from_le_bytes(raw[0..4].try_into()?),
            i32::from_le_bytes(raw[4..8].try_into()?),
            i32::from_le_bytes(raw[8..12].try_into()?),
        );
        let revision = u64::from_le_bytes(raw[12..20].try_into()?);
        let placements = u64::from_le_bytes(raw[20..28].try_into()?);
        Ok(Self {
            chunk,
            revision,
            placements,
        })
    }
}
