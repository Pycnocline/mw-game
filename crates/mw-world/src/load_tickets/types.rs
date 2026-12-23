//! 强制加载票据的值类型、常量、预算与错误定义。

use crate::coords::ChunkPos;
use mw_coord::Coord;
use std::fmt;

/// 存档域名称，供单机与服务端按维度保存和读取加载票。
pub const LOAD_TICKETS_DOMAIN: &str = "load_tickets";
/// 当前加载票存档格式版本号。
pub const LOAD_TICKETS_VERSION: u32 = if mw_coord::WIDE { 2 } else { 1 };
/// 每个世界默认允许的最大去重强制区块数。
pub const DEFAULT_WORLD_TICKET_LIMIT: usize = 256;
/// 服务端单名玩家默认允许的最大去重强制区块数。
pub const DEFAULT_PLAYER_TICKET_LIMIT: usize = 64;
/// 出生区默认水平加载半径（区块）；设为 `0` 关闭出生区强制加载。
pub const DEFAULT_SPAWN_LOAD_RADIUS: u8 = 1;
/// 加载票默认垂直加载半径（区块）。
pub const DEFAULT_TICKET_VERTICAL_RADIUS: u8 = 1;
/// 单张票据允许的最大水平或垂直半径（区块），防止越界展开。
pub const MAX_TICKET_RADIUS: u8 = 16;

/// 加载票来源类型。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum TicketSource {
    /// 出生区常驻票。
    Spawn = 0,
    /// 斜杠指令创建的加载票。
    Command = 1,
    /// 内部接口创建的临时或系统加载票（跨区块设备、维度切换、运输途中等）。
    Internal = 2,
}

impl TicketSource {
    pub(crate) fn from_byte(b: u8) -> Option<Self> {
        match b {
            0 => Some(Self::Spawn),
            1 => Some(Self::Command),
            2 => Some(Self::Internal),
            _ => None,
        }
    }

    /// 返回规范名称，用于命令回显与日志。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Spawn => "spawn",
            Self::Command => "command",
            Self::Internal => "internal",
        }
    }
}

/// 单条加载票记录。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoadTicket {
    /// 票据唯一编号（集合内单调递增）。
    pub id: u64,
    /// 票据来源。
    pub source: TicketSource,
    /// 所有者编号（`0` 表示系统/出生区，非 `0` 为玩家数字编号）。
    pub owner: u64,
    /// 中心区块坐标。
    pub center: ChunkPos,
    /// 水平半径（区块，方形覆盖 `center ± radius_h`）。
    pub radius_h: u8,
    /// 垂直半径（区块，覆盖 `center.y ± radius_v`）。
    pub radius_v: u8,
    /// 可选到期游戏时间（整数游戏毫秒）；`None` 表示永久有效。
    pub expires_at_ms: Option<u64>,
}

impl LoadTicket {
    /// 判断 `pos` 是否落在该票据覆盖范围内。
    pub fn covers(&self, pos: ChunkPos) -> bool {
        let rh = i64::from(self.radius_h);
        let rv = i64::from(self.radius_v);
        (i64::from(pos.x) - i64::from(self.center.x)).abs() <= rh
            && (i64::from(pos.z) - i64::from(self.center.z)).abs() <= rh
            && (i64::from(pos.y) - i64::from(self.center.y)).abs() <= rv
    }

    /// 判断在游戏时刻 `now_ms` 该票据是否已到期。
    pub fn is_expired(&self, now_ms: u64) -> bool {
        self.expires_at_ms.is_some_and(|at| at <= now_ms)
    }

    /// 展开该票据覆盖的所有区块坐标（升序）；若坐标超出 [`Coord`] 范围则返回错误。
    pub fn try_chunks(&self) -> Result<Vec<ChunkPos>, TicketError> {
        validate_radius(self.center, self.radius_h, self.radius_v)?;
        let (rh, rv) = (Coord::from(self.radius_h), Coord::from(self.radius_v));
        let side_h = usize::from(self.radius_h) * 2 + 1;
        let side_v = usize::from(self.radius_v) * 2 + 1;
        let mut out = Vec::with_capacity(side_h * side_h * side_v);
        for x in self.center.x - rh..=self.center.x + rh {
            for y in self.center.y - rv..=self.center.y + rv {
                for z in self.center.z - rh..=self.center.z + rh {
                    out.push(ChunkPos::new(x, y, z));
                }
            }
        }
        Ok(out)
    }
}

/// 加载票预算上限。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TicketBudget {
    /// 世界去重强制区块上限（默认 `256`）。
    pub world_limit: usize,
    /// 单名玩家（`owner != 0`）去重强制区块上限（默认 `64`）。
    pub player_limit: usize,
}

impl Default for TicketBudget {
    fn default() -> Self {
        Self {
            world_limit: DEFAULT_WORLD_TICKET_LIMIT,
            player_limit: DEFAULT_PLAYER_TICKET_LIMIT,
        }
    }
}

/// 加载票操作失败原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TicketError {
    /// 半径超出允许上限或展开后坐标溢出。
    RadiusOutOfRange {
        /// 请求的水平半径。
        radius_h: u8,
        /// 请求的垂直半径。
        radius_v: u8,
    },
    /// 新增或修改票据后世界去重强制区块数超过上限。
    WorldLimitExceeded {
        /// 变更后的去重区块数。
        next: usize,
        /// 当前世界预算上限。
        limit: usize,
    },
    /// 新增或修改票据后单名玩家去重强制区块数超过上限。
    PlayerLimitExceeded {
        /// 所有者编号。
        owner: u64,
        /// 变更后该所有者的去重区块数。
        next: usize,
        /// 当前单玩家预算上限。
        limit: usize,
    },
    /// 找不到指定编号的票据。
    NotFound(u64),
    /// 存档字节损坏或版本不受支持。
    Corrupt(String),
}

impl fmt::Display for TicketError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::RadiusOutOfRange { radius_h, radius_v } => {
                write!(
                    f,
                    "加载票半径超出范围（h={radius_h}, v={radius_v}，上限 {MAX_TICKET_RADIUS}）"
                )
            }
            Self::WorldLimitExceeded { next, limit } => {
                write!(
                    f,
                    "超过世界强制加载预算上限（需要 {next} 块，上限 {limit}）"
                )
            }
            Self::PlayerLimitExceeded { owner, next, limit } => write!(
                f,
                "超过玩家 #{owner} 强制加载预算上限（需要 {next} 块，上限 {limit}）"
            ),
            Self::NotFound(id) => write!(f, "找不到加载票 #{id}"),
            Self::Corrupt(msg) => write!(f, "加载票数据损坏：{msg}"),
        }
    }
}

impl std::error::Error for TicketError {}

pub(crate) fn validate_radius(
    center: ChunkPos,
    radius_h: u8,
    radius_v: u8,
) -> Result<(), TicketError> {
    if radius_h > MAX_TICKET_RADIUS || radius_v > MAX_TICKET_RADIUS {
        return Err(TicketError::RadiusOutOfRange { radius_h, radius_v });
    }
    let (rh, rv) = (Coord::from(radius_h), Coord::from(radius_v));
    let ok = center.x.checked_sub(rh).is_some()
        && center.x.checked_add(rh).is_some()
        && center.y.checked_sub(rv).is_some()
        && center.y.checked_add(rv).is_some()
        && center.z.checked_sub(rh).is_some()
        && center.z.checked_add(rh).is_some();
    if !ok {
        return Err(TicketError::RadiusOutOfRange { radius_h, radius_v });
    }
    Ok(())
}
