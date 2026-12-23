use crate::{
    codec::{put, Input},
    WireError,
    WireError::*,
};
pub const WIRE_VERSION: u16 = 1;
pub const MAX_FRAME: usize = 1 << 20;
pub fn negotiate(local: &[u16], remote: &[u16]) -> Option<u16> {
    local.iter().copied().filter(|n| remote.contains(n)).max()
}

pub fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for b in bytes {
        crc ^= u32::from(*b);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb88320 & 0u32.wrapping_sub(crc & 1));
        }
    }
    !crc
}

/// Use the wire tags in the golden frames, never a cast of this API enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Table = 1,
    ChunkFull = 2,
    ChunkDelta = 3,
    Entity = 4,
    Request = 5,
    /// 世界环境快照同步消息；预留标签 6、7 供实体表与增量同步（#975）使用。
    Environment = 8,
    /// Append-only `"actor"` kind name table update.
    ActorTable = 6,
    /// Incremental actor lifecycle and pose delta batch.
    ActorDelta = 7,
    /// Append-only `"item"` name table update used by drop entity payloads.
    ItemTable = 9,
    /// 带租约和输入序号的位姿请求。
    PlayerMove = 11,
    /// 自己的权威位姿与完整可见玩家集合。
    Presence = 12,
    /// 随整帧区块发送的按列水色。
    WaterTones = 13,
    /// 还没确认的一段移动路径。
    PlayerPath = 14,
}
impl Kind {
    pub(crate) fn tag(self) -> u8 {
        match self {
            Self::ChunkFull => 1,
            Self::Table => 2,
            Self::ChunkDelta => 3,
            Self::Entity => 4,
            Self::Request => 5,
            Self::Environment => 8,
            Self::ActorTable => 6,
            Self::ActorDelta => 7,
            Self::ItemTable => 9,
            Self::PlayerMove => 11,
            Self::Presence => 12,
            Self::WaterTones => 13,
            Self::PlayerPath => 14,
        }
    }
    fn read(n: u8) -> Result<Self, WireError> {
        Ok(match n {
            1 => Self::ChunkFull,
            2 => Self::Table,
            3 => Self::ChunkDelta,
            4 => Self::Entity,
            5 => Self::Request,
            8 => Self::Environment,
            6 => Self::ActorTable,
            7 => Self::ActorDelta,
            9 => Self::ItemTable,
            11 => Self::PlayerMove,
            12 => Self::Presence,
            13 => Self::WaterTones,
            14 => Self::PlayerPath,
            _ => return Err(BadKind(n)),
        })
    }
}

/// Empty output means the frame does not fit. Use try_seal to inspect the error.
pub fn seal(version: u16, kind: Kind, payload: &[u8]) -> Vec<u8> {
    try_seal(version, kind, payload).unwrap_or_default()
}
pub fn try_seal(version: u16, kind: Kind, payload: &[u8]) -> Result<Vec<u8>, WireError> {
    let mut out = b"MW".to_vec();
    out.extend(version.to_le_bytes());
    out.push(kind.tag());
    put(&mut out, payload.len() as u64);
    let size = out.len() + payload.len() + 4;
    if size > MAX_FRAME {
        return Err(TooLarge(size));
    }
    out.extend(payload);
    out.extend(crc32(&out).to_le_bytes());
    Ok(out)
}

pub fn open(frame: &[u8]) -> Result<(u16, Kind, &[u8]), WireError> {
    let mut input = Input::new(frame)?;
    if input.take(2)? != b"MW" {
        return Err(BadMagic);
    }
    let version = u16::from_le_bytes([input.byte()?, input.byte()?]);
    if version != WIRE_VERSION {
        return Err(BadVersion(version));
    }
    let kind = Kind::read(input.byte()?)?;
    let len = match input.num() {
        Err(BadVarint) => return Err(BadCrc),
        other => usize::try_from(other?).map_err(|_| TooLarge(usize::MAX))?,
    };
    let total = len.saturating_add(frame.len() - input.0.len() + 4);
    if total > MAX_FRAME {
        return Err(TooLarge(total));
    }
    if input.0.len() < 4 {
        return Err(Truncated);
    }
    let (body, sum) = frame.split_at(frame.len() - 4);
    if sum != crc32(body).to_le_bytes() {
        // A longer advertised size can indicate truncation or a flipped length.
        // A genuine full chunk requires at least six bytes of payload.
        if total > frame.len() && (kind != Kind::ChunkFull || input.0.len() < 10) {
            return Err(Truncated);
        }
        return Err(BadCrc);
    }
    if total != frame.len() {
        return Err(BadRun);
    }
    Ok((version, kind, input.take(len)?))
}
