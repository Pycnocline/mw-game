//! 玩家走过的一段路。服务端逐步核对，回复里说明确认到哪一步。
//!
//! 每帧带上全部还没确认的步子，所以丢一帧或晚到一帧都不缺内容，服务端按步子编号去重。
use crate::{
    codec::{put, Input},
    open, try_seal, Kind, MoveMeta, PlayerPose, WireError,
    WireError::BadRun,
    WIRE_VERSION,
};

/// 一帧最多带多少步。全都站在结构上时也装得进一个请求。
pub const MAX_PATH_STEPS: usize = 150;
/// 步子最多可以是多久以前的，毫秒。
pub const MAX_STEP_AGE_MS: u32 = 60_000;

/// 路上的一个位置。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PathStep {
    /// 编号，从 1 起严格递增，允许跳号。
    pub sequence: u64,
    /// 发出这一帧时，它是多少毫秒以前走到的。
    pub age_ms: u32,
    /// 走到了哪里。
    pub pose: PlayerPose,
}

/// 从上次确认处到现在走过的路。
#[derive(Clone, Debug, PartialEq)]
pub struct PlayerPath {
    /// 服务端签发的租约。
    pub lease: u64,
    /// 客户端已经应用到哪一次校正。对不上时服务端不看这段路，只回当前位置。
    pub turn: u32,
    /// 有挖放还没得到服务端答复，路可能经过服务端还没改的方块。
    pub unsettled: bool,
    /// 由旧到新，至少一步。
    pub steps: Vec<PathStep>,
}

impl PlayerPath {
    fn check(&self) -> Result<(), WireError> {
        let steps = &self.steps;
        let first = steps.first().ok_or(BadRun)?;
        let ordered = steps
            .windows(2)
            .all(|w| w[0].sequence < w[1].sequence && w[0].age_ms >= w[1].age_ms);
        (self.lease != 0
            && first.sequence != 0
            && steps.len() <= MAX_PATH_STEPS
            && first.age_ms <= MAX_STEP_AGE_MS
            && ordered)
            .then_some(())
            .ok_or(BadRun)
    }

    fn encode_body(&self) -> Result<Vec<u8>, WireError> {
        self.check()?;
        let mut out = Vec::new();
        put(&mut out, self.lease);
        put(&mut out, u64::from(self.turn));
        out.push(u8::from(self.unsettled));
        put(&mut out, self.steps.len() as u64);
        let mut previous = 0;
        for step in &self.steps {
            put(&mut out, step.sequence - previous);
            previous = step.sequence;
            put(&mut out, u64::from(step.age_ms));
            step.pose.write(&mut out)?;
        }
        Ok(out)
    }

    /// 编码一段路。
    pub fn seal(&self) -> Result<Vec<u8>, WireError> {
        try_seal(WIRE_VERSION, Kind::PlayerPath, &self.encode_body()?)
    }

    /// 编码一段携带版本化 [`MoveMeta`] 扩展段的路。
    pub fn seal_with_meta(&self, meta: &MoveMeta) -> Result<Vec<u8>, WireError> {
        let mut out = self.encode_body()?;
        meta.write(&mut out)?;
        try_seal(WIRE_VERSION, Kind::PlayerPath, &out)
    }

    fn read_body(input: &mut Input<'_>) -> Result<Self, WireError> {
        let lease = input.num()?;
        let turn = input.small()?;
        let unsettled = match input.byte()? {
            0 => false,
            1 => true,
            _ => return Err(BadRun),
        };
        let count = input.small()? as usize;
        if count > MAX_PATH_STEPS {
            return Err(BadRun);
        }
        let mut steps = Vec::with_capacity(count);
        let mut previous = 0u64;
        for _ in 0..count {
            previous = previous.checked_add(input.num()?).ok_or(BadRun)?;
            steps.push(PathStep {
                sequence: previous,
                age_ms: input.small()?,
                pose: PlayerPose::read(input)?,
            });
        }
        let path = Self {
            lease,
            turn,
            unsettled,
            steps,
        };
        path.check()?;
        Ok(path)
    }

    /// 解码整帧。编号不递增、时间倒流、步数超限或有多余字节都拒收。
    pub fn open(frame: &[u8]) -> Result<Self, WireError> {
        let (_, kind, body) = open(frame)?;
        if kind != Kind::PlayerPath {
            return Err(WireError::BadKind(kind.tag()));
        }
        let mut input = Input::new(body)?;
        let path = Self::read_body(&mut input)?;
        input.end()?;
        Ok(path)
    }

    /// 解码整帧，允许末尾附带单个合法 [`MoveMeta`] 扩展段。
    pub fn open_with_meta(frame: &[u8]) -> Result<(Self, Option<MoveMeta>), WireError> {
        let (_, kind, body) = open(frame)?;
        if kind != Kind::PlayerPath {
            return Err(WireError::BadKind(kind.tag()));
        }
        let mut input = Input::new(body)?;
        let path = Self::read_body(&mut input)?;
        let meta = MoveMeta::read_optional(&mut input)?;
        input.end()?;
        Ok((path, meta))
    }
}
