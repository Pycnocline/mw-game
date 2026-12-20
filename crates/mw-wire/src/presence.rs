//! 移动提议与可见玩家全量帧。身份仅由服务端从票据解析，移动帧不携带姓名或玩家号。
use crate::{
    codec::{bytes, put, Input},
    open, try_seal, Kind, WireError,
    WireError::BadRun,
    WIRE_VERSION,
};
use std::f32::consts::{FRAC_PI_2, TAU};

/// 限制单个可见集合的解码和绘制开销。
pub const MAX_VISIBLE_PLAYERS: usize = 256;

/// 与相机使用相同轴向和弧度的位姿。偏航零朝 -Z，右转及仰头为正。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlayerPose {
    /// 脚底中心，单位为格。
    pub feet: [f32; 3],
    /// 身体朝向与视线的水平分量。
    pub yaw: f32,
    /// 视线俯仰。
    pub pitch: f32,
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

impl PlayerPose {
    fn check(self) -> Result<Self, WireError> {
        if self.feet.iter().all(|x| x.abs() <= 16_777_216.)
            && (0.0..=TAU).contains(&self.yaw)
            && self.pitch.abs() <= FRAC_PI_2
        {
            Ok(self)
        } else {
            Err(BadRun)
        }
    }

    fn write(self, out: &mut Vec<u8>) -> Result<(), WireError> {
        self.check()?;
        for n in self.feet.into_iter().chain([self.yaw, self.pitch]) {
            out.extend(n.to_le_bytes());
        }
        Ok(())
    }

    fn read(input: &mut Input<'_>) -> Result<Self, WireError> {
        let mut f = || -> Result<f32, WireError> {
            Ok(f32::from_le_bytes(input.take(4)?.try_into().unwrap()))
        };
        Self {
            feet: [f()?, f()?, f()?],
            yaw: f()?,
            pitch: f()?,
        }
        .check()
    }
}

fn payload(frame: &[u8], expected: Kind) -> Result<Input<'_>, WireError> {
    let (_, kind, body) = open(frame)?;
    if kind != expected {
        return Err(WireError::BadKind(kind.tag()));
    }
    Input::new(body)
}

impl PlayerMove {
    fn check(self) -> Result<Self, WireError> {
        if self == Self::default() || (self.lease != 0 && self.sequence != 0) {
            Ok(self)
        } else {
            Err(BadRun)
        }
    }

    /// 编码一帧入场、移动或离开请求。
    pub fn seal(self) -> Result<Vec<u8>, WireError> {
        self.check()?;
        let mut out = Vec::new();
        put(&mut out, self.lease);
        put(&mut out, self.sequence);
        out.push(u8::from(self.pose.is_some()));
        if let Some(pose) = self.pose {
            pose.write(&mut out)?;
        }
        try_seal(WIRE_VERSION, Kind::PlayerMove, &out)
    }

    /// 解码完整移动帧，拒绝非有限坐标、无效租约与多余字节。
    pub fn open(frame: &[u8]) -> Result<Self, WireError> {
        let mut input = payload(frame, Kind::PlayerMove)?;
        let lease = input.num()?;
        let sequence = input.num()?;
        let pose = match input.byte()? {
            0 => None,
            1 => Some(PlayerPose::read(&mut input)?),
            _ => return Err(BadRun),
        };
        input.end()?;
        Self {
            lease,
            sequence,
            pose,
        }
        .check()
    }
}

impl Presence {
    /// 编码可见玩家快照，拒绝重复编号。
    pub fn seal(&self) -> Result<Vec<u8>, WireError> {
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
        try_seal(WIRE_VERSION, Kind::Presence, &out)
    }

    /// 全帧验证通过后才可用作替换基线。
    pub fn open(frame: &[u8]) -> Result<Self, WireError> {
        let mut input = payload(frame, Kind::Presence)?;
        let lease = input.next_rev(0)?;
        let sequence = input.num()?;
        let pose = PlayerPose::read(&mut input)?;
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
                pose: PlayerPose::read(&mut input)?,
            });
        }
        input.end()?;
        Ok(Self {
            lease,
            sequence,
            pose,
            players,
        })
    }
}
