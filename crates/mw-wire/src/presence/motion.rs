//! 玩家位姿帧的可选版本化运动元数据（`EXT_TAG = 0xA1`，格式版本 `1`）。
//!
//! 携带跨模块统一的 `(dim, space, time_ms, version)` 参考系身份与采样时间戳、
//! 运动约束类别（被动、主动、坐席/附着约束、自由漂浮）及局部相对速度。
//! 未携带扩展段时，[`PlayerMove::seal`] 与 [`Presence::seal`] 输出与既有固定样例逐字节一致。

use super::{payload, PlayerMove, PlayerPose, Presence};
use crate::{
    codec::{bytes, put, Input},
    try_seal, Kind, WireError,
    WireError::BadRun,
    WIRE_VERSION,
};

/// 附加运动元数据扩展段的前导标记（区别于 `0x00` 尾随脏字节）。
pub const MOTION_EXT_TAG: u8 = 0xA1;
/// 附加运动元数据扩展段的当前格式版本号。
pub const MOTION_META_FORMAT: u8 = 1;
/// 单条维度标识字符串的字节上限。
pub const MAX_DIM_LEN: usize = 64;
/// 线上传输的相对速度单分量绝对值上限（格/秒）。
pub const MAX_REL_SPEED: f32 = 512.0;

/// 跨模块共享的参考系身份与采样时间戳（与掉落物同步约定一致）。
///
/// `space` 仅在 `dim` 内唯一；跨维度不得仅凭 `space` 匹配。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrameStamp {
    /// 格式版本 tag，当前恒为 [`MOTION_META_FORMAT`]（`1`）。
    pub format: u8,
    /// 维度稳定标识（如 `"base:overworld"`）。
    pub dim: String,
    /// 附着空间编号；普通世界为 `None`。
    pub space: Option<u32>,
    /// 服务端权威采样游戏时刻（整数毫秒）。
    pub time_ms: u64,
    /// 同一 `(dim, space)` 内单调递增的轨迹或状态修订号。
    pub version: u64,
}

impl FrameStamp {
    /// 构造当前格式版本的参考系戳记。
    pub fn new(dim: impl Into<String>, space: Option<u32>, time_ms: u64, version: u64) -> Self {
        Self {
            format: MOTION_META_FORMAT,
            dim: dim.into(),
            space,
            time_ms,
            version,
        }
    }

    /// 校验格式版本与维度标识合法性。
    pub fn check(&self) -> Result<(), WireError> {
        if self.format != MOTION_META_FORMAT || !valid_dim_id(&self.dim) {
            return Err(BadRun);
        }
        Ok(())
    }

    /// 写入规范编码的参考系戳记。
    pub fn write(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        self.check()?;
        out.push(self.format);
        bytes(out, self.dim.as_bytes());
        match self.space {
            None => out.push(0),
            Some(id) => {
                out.push(1);
                put(out, u64::from(id));
            }
        }
        put(out, self.time_ms);
        put(out, self.version);
        Ok(())
    }

    /// 读取并校验参考系戳记。
    pub(crate) fn read(input: &mut Input<'_>) -> Result<Self, WireError> {
        let format = input.byte()?;
        if format != MOTION_META_FORMAT {
            return Err(BadRun);
        }
        let dim = std::str::from_utf8(input.bytes()?)
            .map_err(|_| BadRun)?
            .to_owned();
        if !valid_dim_id(&dim) {
            return Err(BadRun);
        }
        let space = match input.byte()? {
            0 => None,
            1 => Some(u32::try_from(input.num()?).map_err(|_| BadRun)?),
            _ => return Err(BadRun),
        };
        let time_ms = input.num()?;
        let version = input.num()?;
        Ok(Self {
            format,
            dim,
            space,
            time_ms,
            version,
        })
    }
}

/// 玩家在当前物理步中的运动约束类别。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum MotionMode {
    /// 无主动移动输入，随参考系静止或被动滑行。
    #[default]
    Passive = 0,
    /// 带主动行走、疾跑或起跳输入。
    Active = 1,
    /// 受刚性坐席或显式附着约束锁定（如驾驶座、磁力靴、安全绳）。
    Seated = 2,
    /// 无支撑且无约束的失重自由漂浮。
    FreeFloat = 3,
}

impl MotionMode {
    fn from_byte(b: u8) -> Result<Self, WireError> {
        match b {
            0 => Ok(Self::Passive),
            1 => Ok(Self::Active),
            2 => Ok(Self::Seated),
            3 => Ok(Self::FreeFloat),
            _ => Err(BadRun),
        }
    }
}

/// 当前参考系下的相对运动状态。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MotionState {
    /// 运动约束类别。
    pub mode: MotionMode,
    /// 当前参考系中的相对速度（格/秒）；普通世界为世界速度，舱内为局部格子速度。
    pub rel_vel: [f32; 3],
    /// 是否携带显式附着约束（仅作声明，服务端独立核验）。
    pub constraint_active: bool,
}

impl MotionState {
    /// 校验相对速度分量均有限且在协议界限内。
    pub fn check(&self) -> Result<(), WireError> {
        if self
            .rel_vel
            .iter()
            .all(|v| v.is_finite() && v.abs() <= MAX_REL_SPEED)
        {
            Ok(())
        } else {
            Err(BadRun)
        }
    }

    fn write(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        self.check()?;
        let tag = (self.mode as u8) | (u8::from(self.constraint_active) << 2);
        out.push(tag);
        for v in self.rel_vel {
            out.extend(v.to_le_bytes());
        }
        Ok(())
    }

    fn read(input: &mut Input<'_>) -> Result<Self, WireError> {
        let tag = input.byte()?;
        if (tag >> 3) != 0 {
            return Err(BadRun);
        }
        let mode = MotionMode::from_byte(tag & 0x03)?;
        let constraint_active = (tag & 0x04) != 0;
        let mut f = || -> Result<f32, WireError> {
            Ok(f32::from_le_bytes(input.take(4)?.try_into().unwrap()))
        };
        let state = Self {
            mode,
            rel_vel: [f()?, f()?, f()?],
            constraint_active,
        };
        state.check()?;
        Ok(state)
    }
}

/// 附加在 [`PlayerMove`] 或 [`Presence`] 帧尾的版本化运动元数据。
#[derive(Clone, Debug, PartialEq)]
pub struct MoveMeta {
    /// 参考系身份与采样时间戳。
    pub stamp: FrameStamp,
    /// 当前运动模式与相对速度。
    pub motion: MotionState,
}

impl MoveMeta {
    /// 写入带 [`MOTION_EXT_TAG`] 前导标记的扩展段。
    pub(crate) fn write(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        out.push(MOTION_EXT_TAG);
        self.stamp.write(out)?;
        self.motion.write(out)
    }

    /// 若输入仍有剩余字节，须匹配 [`MOTION_EXT_TAG`] 并完整解码；否则拒绝脏字节。
    pub(crate) fn read_optional(input: &mut Input<'_>) -> Result<Option<Self>, WireError> {
        if input.0.is_empty() {
            return Ok(None);
        }
        if input.byte()? != MOTION_EXT_TAG {
            return Err(BadRun);
        }
        let stamp = FrameStamp::read(input)?;
        let motion = MotionState::read(input)?;
        Ok(Some(Self { stamp, motion }))
    }
}

/// 校验维度标识：非空、长度有界、无首尾空白、仅含常见稳定字符。
pub fn valid_dim_id(dim: &str) -> bool {
    !dim.is_empty()
        && dim.len() <= MAX_DIM_LEN
        && dim.trim() == dim
        && dim
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b':' | b'_' | b'-' | b'.' | b'/'))
}

impl PlayerMove {
    /// 编码携带版本化运动元数据的移动帧。
    pub fn seal_with_meta(self, meta: &MoveMeta) -> Result<Vec<u8>, WireError> {
        let mut out = self.encode_body()?;
        meta.write(&mut out)?;
        try_seal(WIRE_VERSION, Kind::PlayerMove, &out)
    }

    /// 解码移动帧，允许末尾附带单个合法 [`MoveMeta`] 扩展段。
    pub fn open_with_meta(frame: &[u8]) -> Result<(Self, Option<MoveMeta>), WireError> {
        let mut input = payload(frame, Kind::PlayerMove)?;
        let mv = Self::read_body(&mut input)?;
        let meta = MoveMeta::read_optional(&mut input)?;
        input.end()?;
        Ok((mv, meta))
    }

    pub(super) fn read_body(input: &mut Input<'_>) -> Result<Self, WireError> {
        let lease = input.num()?;
        let sequence = input.num()?;
        let pose = match input.byte()? {
            0 => None,
            1 => Some(PlayerPose::read(input)?),
            _ => return Err(BadRun),
        };
        Self {
            lease,
            sequence,
            pose,
        }
        .check()
    }
}

impl Presence {
    /// 编码携带版本化运动元数据的可见玩家快照帧。
    pub fn seal_with_meta(&self, meta: &MoveMeta) -> Result<Vec<u8>, WireError> {
        let mut out = self.encode_body()?;
        meta.write(&mut out)?;
        try_seal(WIRE_VERSION, Kind::Presence, &out)
    }

    /// 解码可见玩家快照帧，允许末尾附带单个合法 [`MoveMeta`] 扩展段。
    pub fn open_with_meta(frame: &[u8]) -> Result<(Self, Option<MoveMeta>), WireError> {
        let mut input = payload(frame, Kind::Presence)?;
        let snap = Self::read_body(&mut input)?;
        let meta = MoveMeta::read_optional(&mut input)?;
        input.end()?;
        Ok((snap, meta))
    }
}
