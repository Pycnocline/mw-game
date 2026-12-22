//! 移动提议与可见玩家全量帧。身份仅由服务端从票据解析，移动帧不携带姓名或玩家号。
mod motion;

pub use motion::{
    valid_dim_id, FrameStamp, MotionMode, MotionState, MoveMeta, MAX_DIM_LEN, MAX_REL_SPEED,
    MOTION_EXT_TAG, MOTION_META_FORMAT,
};

use crate::{
    codec::{bytes, put, Input},
    held, open, try_seal, HeldList, Kind, WireError,
    WireError::BadRun,
    WIRE_VERSION,
};
use std::f32::consts::{FRAC_PI_2, TAU};

/// 限制单个可见集合的解码和绘制开销。
pub const MAX_VISIBLE_PLAYERS: usize = 256;

/// 站在会动的结构（大环、载具）上时，在它格子里的位姿。结构怎么转都不影响这份坐标，
/// 所以传输延迟不会让人看起来从甲板上滑开。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Aboard {
    /// 附着空间的编号，在所在维度内唯一。
    pub space: u32,
    /// 脚底中心，格子坐标。
    pub feet: [f32; 3],
    /// 偏航，相对格子的轴向。
    pub yaw: f32,
    /// 俯仰，相对格子里的上方。
    pub pitch: f32,
}

/// 与相机使用相同轴向和弧度的位姿。偏航零朝 -Z，右转及仰头为正。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlayerPose {
    /// 脚底中心，单位为格。
    pub feet: [f32; 3],
    /// 身体朝向与视线的水平分量。
    pub yaw: f32,
    /// 视线俯仰。
    pub pitch: f32,
    /// 站在会动的结构上时的格子坐标。此时 `feet` 由服务端按结构此刻的姿态算出，
    /// 客户端报的 `feet` 不采用。
    pub aboard: Option<Aboard>,
    /// 刚用升降台跨层时的方向：跳跃上行、潜行下行。服务端只用来核对本次移动，不转发。
    pub lift: Option<LiftDir>,
}

/// 升降台跨层的方向。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LiftDir {
    /// 跳跃上行。
    Up,
    /// 潜行下行。
    Down,
}

/// 零租约、零序号用于领取新租约。其余请求都须带服务端签发的租约。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlayerMove {
    /// 本次上线的租约。
    pub lease: u64,
    /// 租约内单调递增的输入序号。
    pub sequence: u64,
    /// 有租约时为空代表主动退出。
    pub pose: Option<PlayerPose>,
}

/// 单个可见玩家。显示名不可用于授权。
#[derive(Clone, Debug, PartialEq)]
pub struct VisiblePlayer {
    /// 世界内的稳定玩家编号。
    pub id: u64,
    /// 由服务端选择的显示名，允许同名。
    pub name: String,
    /// 服务端最近一次接受的位姿。
    pub pose: PlayerPose,
}

/// 仅对应本次请求的权威回执。可见名单按玩家号升序，客户端整批替换。
#[derive(Clone, Debug, PartialEq)]
pub struct Presence {
    /// 当前租约。
    pub lease: u64,
    /// 已处理的输入序号。
    pub sequence: u64,
    /// 请求者自己的权威位姿，用于纠正越界移动。
    pub pose: PlayerPose,
    /// 该请求者可见的其他玩家。
    pub players: Vec<VisiblePlayer>,
    /// 他们手里拿着什么；没变化时为空。
    pub held: Option<HeldList>,
}

/// 允许短的可打印姓名，拒绝空白、控制字符和双向文本覆盖。
pub fn valid_player_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name.trim() == name
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | ' ' | '·'))
}

/// 一组脚底位置与朝向，世界坐标和格子坐标用同一套界限和编码。
struct Stance([f32; 3], f32, f32);

impl Stance {
    fn check(self) -> Result<Self, WireError> {
        let Self(feet, yaw, pitch) = &self;
        if feet.iter().all(|x| x.abs() <= 16_777_216.)
            && (0.0..=TAU).contains(yaw)
            && pitch.abs() <= FRAC_PI_2
        {
            Ok(self)
        } else {
            Err(BadRun)
        }
    }

    fn write(self, out: &mut Vec<u8>) -> Result<(), WireError> {
        let Self(feet, yaw, pitch) = self.check()?;
        for n in feet.into_iter().chain([yaw, pitch]) {
            out.extend(n.to_le_bytes());
        }
        Ok(())
    }

    pub(super) fn read(input: &mut Input<'_>) -> Result<Self, WireError> {
        let mut f = || -> Result<f32, WireError> {
            Ok(f32::from_le_bytes(input.take(4)?.try_into().unwrap()))
        };
        Self([f()?, f()?, f()?], f()?, f()?).check()
    }
}

impl PlayerPose {
    fn write(self, out: &mut Vec<u8>) -> Result<(), WireError> {
        Stance(self.feet, self.yaw, self.pitch).write(out)?;
        // 低位是“在结构上”，其余两位是升降台方向。
        let lift = match self.lift {
            None => 0,
            Some(LiftDir::Up) => 1,
            Some(LiftDir::Down) => 2,
        };
        out.push(u8::from(self.aboard.is_some()) | (lift << 1));
        if let Some(a) = self.aboard {
            put(out, u64::from(a.space));
            Stance(a.feet, a.yaw, a.pitch).write(out)?;
        }
        Ok(())
    }

    pub(super) fn read(input: &mut Input<'_>) -> Result<Self, WireError> {
        let Stance(feet, yaw, pitch) = Stance::read(input)?;
        let tag = input.byte()?;
        let lift = match tag >> 1 {
            0 => None,
            1 => Some(LiftDir::Up),
            2 => Some(LiftDir::Down),
            _ => return Err(BadRun),
        };
        let aboard = match tag & 1 {
            0 => None,
            1 => {
                let space = u32::try_from(input.num()?).map_err(|_| BadRun)?;
                let Stance(feet, yaw, pitch) = Stance::read(input)?;
                Some(Aboard {
                    space,
                    feet,
                    yaw,
                    pitch,
                })
            }
            _ => return Err(BadRun),
        };
        Ok(Self {
            feet,
            yaw,
            pitch,
            aboard,
            lift,
        })
    }
}

pub(super) fn payload(frame: &[u8], expected: Kind) -> Result<Input<'_>, WireError> {
    let (_, kind, body) = open(frame)?;
    if kind != expected {
        return Err(WireError::BadKind(kind.tag()));
    }
    Input::new(body)
}

impl PlayerMove {
    pub(super) fn check(self) -> Result<Self, WireError> {
        if self == Self::default() || (self.lease != 0 && self.sequence != 0) {
            Ok(self)
        } else {
            Err(BadRun)
        }
    }

    pub(super) fn encode_body(self) -> Result<Vec<u8>, WireError> {
        self.check()?;
        let mut out = Vec::new();
        put(&mut out, self.lease);
        put(&mut out, self.sequence);
        out.push(u8::from(self.pose.is_some()));
        if let Some(pose) = self.pose {
            pose.write(&mut out)?;
        }
        Ok(out)
    }

    /// 编码一帧入场、移动或离开请求。
    pub fn seal(self) -> Result<Vec<u8>, WireError> {
        try_seal(WIRE_VERSION, Kind::PlayerMove, &self.encode_body()?)
    }

    /// 解码完整移动帧，拒绝非有限坐标、无效租约与多余字节。
    pub fn open(frame: &[u8]) -> Result<Self, WireError> {
        let mut input = payload(frame, Kind::PlayerMove)?;
        let mv = Self::read_body(&mut input)?;
        input.end()?;
        Ok(mv)
    }
}

impl Presence {
    pub(super) fn encode_body(&self) -> Result<Vec<u8>, WireError> {
        if self.lease == 0 || self.players.len() > MAX_VISIBLE_PLAYERS {
            return Err(BadRun);
        }
        let mut out = Vec::new();
        put(&mut out, self.lease);
        put(&mut out, self.sequence);
        self.pose.write(&mut out)?;
        put(&mut out, self.players.len() as u64);
        let mut previous = 0;
        for player in &self.players {
            if player.id <= previous || !valid_player_name(&player.name) {
                return Err(BadRun);
            }
            previous = player.id;
            put(&mut out, player.id);
            bytes(&mut out, player.name.as_bytes());
            player.pose.write(&mut out)?;
        }
        held::write(&mut out, self.held.as_ref())?;
        Ok(out)
    }

    pub(super) fn read_body(input: &mut Input<'_>) -> Result<Self, WireError> {
        let lease = input.next_rev(0)?;
        let sequence = input.num()?;
        let pose = PlayerPose::read(input)?;
        let count = input.small()? as usize;
        if count > MAX_VISIBLE_PLAYERS {
            return Err(BadRun);
        }
        let mut players = Vec::with_capacity(count);
        let mut previous = 0;
        for _ in 0..count {
            let id = input.next_rev(previous)?;
            previous = id;
            let name = std::str::from_utf8(input.bytes()?).map_err(|_| BadRun)?;
            if !valid_player_name(name) {
                return Err(BadRun);
            }
            players.push(VisiblePlayer {
                id,
                name: name.to_owned(),
                pose: PlayerPose::read(input)?,
            });
        }
        let held = held::read(input)?;
        Ok(Self {
            lease,
            sequence,
            pose,
            players,
            held,
        })
    }

    /// 编码可见玩家快照，拒绝重复编号。
    pub fn seal(&self) -> Result<Vec<u8>, WireError> {
        try_seal(WIRE_VERSION, Kind::Presence, &self.encode_body()?)
    }

    /// 全帧验证通过后才可用作替换基线。
    pub fn open(frame: &[u8]) -> Result<Self, WireError> {
        let mut input = payload(frame, Kind::Presence)?;
        let snap = Self::read_body(&mut input)?;
        input.end()?;
        Ok(snap)
    }
}
