//! 世界环境快照同步消息的编码、解码与线框封装。
//!
//! 载荷由修订号（varint）和 [`Environment::to_bytes`] 的规范字节序列组成，
//! 通过 [`Kind::Environment`]（线标签 `8`）发送。

use crate::{
    codec::{bytes, put, Input},
    frame::{open, try_seal, Kind},
    WireError,
};
use mw_world::environment::Environment;

/// 世界环境快照同步消息。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnvironmentSync {
    /// 单调递增的环境快照修订号。
    pub revision: u64,
    /// 权威环境状态（含模拟时钟、太阳偏移、昼夜长度与天气标识）。
    pub env: Environment,
}

/// 将 [`EnvironmentSync`] 编码为规范载荷字节。
pub fn encode_environment(sync: &EnvironmentSync) -> Vec<u8> {
    let mut out = Vec::new();
    put(&mut out, sync.revision);
    bytes(&mut out, &sync.env.to_bytes());
    out
}

/// 从载荷字节解码 [`EnvironmentSync`]，校验边界、尾部多余字节与环境格式。
pub fn decode_environment(payload: &[u8]) -> Result<EnvironmentSync, WireError> {
    let mut input = Input::new(payload)?;
    let revision = input.num()?;
    let raw = input.bytes()?;
    let env = Environment::from_bytes(raw).map_err(|_| WireError::BadRun)?;
    input.end()?;
    Ok(EnvironmentSync { revision, env })
}

/// 将 [`EnvironmentSync`] 封装为带魔数、版本号与 CRC32 的 [`Kind::Environment`] 线框。
pub fn seal_environment(version: u16, sync: &EnvironmentSync) -> Result<Vec<u8>, WireError> {
    try_seal(version, Kind::Environment, &encode_environment(sync))
}

/// 校验并打开线框，解码其中的 [`EnvironmentSync`]；非环境帧返回 [`WireError::BadKind`]。
pub fn open_environment(frame: &[u8]) -> Result<(u16, EnvironmentSync), WireError> {
    let (version, kind, payload) = open(frame)?;
    if kind != Kind::Environment {
        return Err(WireError::BadKind(kind.tag()));
    }
    Ok((version, decode_environment(payload)?))
}
