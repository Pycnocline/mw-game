//! 区块锚设备的值类型、常量、状态与错误定义。
//!
//! 只使用整数游戏毫秒与区块坐标，不依赖墙钟、图形或网络框架。

use mw_world::{BlockPos, ChunkPos, TicketError, DEFAULT_TICKET_VERTICAL_RADIUS};
use std::fmt;

/// 区块锚独立存档域名称（单机与服务端同名同字节）。
pub const CHUNK_ANCHOR_DOMAIN: &str = "chunk_anchor";
/// 区块锚存档格式版本号。
pub const CHUNK_ANCHOR_VERSION: u32 = 1;
/// 区块锚默认水平加载半径（区块，对应 `3×3` 水平范围）。
pub const CHUNK_ANCHOR_RADIUS_H: u8 = 1;
/// 区块锚默认垂直加载半径（区块，与加载票默认值一致，对应 `3×3×3`）。
pub const CHUNK_ANCHOR_RADIUS_V: u8 = DEFAULT_TICKET_VERTICAL_RADIUS;
/// 断电宽限期长度（整数游戏毫秒，60 秒）。
pub const CHUNK_ANCHOR_GRACE_MS: u64 = 60_000;
/// 单机模式下固定使用的本地放置者编号（避开保留给系统的 `0`）。
pub const LOCAL_OWNER_ID: u64 = 1;

/// 区块锚在多维度世界中的唯一索引键（按维度名与世界坐标字典序排列）。
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AnchorKey {
    /// 所属维度稳定标识。
    pub dimension: String,
    /// 设备所在的世界方块坐标。
    pub pos: BlockPos,
}

impl AnchorKey {
    /// 构造维度与坐标组成的锚点键。
    pub fn new(dimension: impl Into<String>, pos: BlockPos) -> Self {
        Self {
            dimension: dimension.into(),
            pos,
        }
    }
}

/// 区块锚当前的供电与加载票状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AnchorState {
    /// 正在通电，持有无到期时间的内部加载票。
    Powered,
    /// 已断电但仍在 60 秒游戏时间宽限期内，加载票尚未失效。
    Grace {
        /// 本次断电开始时的整数游戏毫秒。
        unpowered_since_ms: u64,
    },
    /// 断电累计满 60 秒游戏时间，加载票已撤销。
    Expired,
    /// 复电后尝试重新开票，但世界或玩家强制加载预算已满。
    WaitingBudget {
        /// 可直接向玩家展示或记录的预算受限原因。
        reason: String,
    },
}

/// 单台区块锚设备的完整持久状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChunkAnchor {
    /// 所属维度稳定标识。
    pub dimension: String,
    /// 设备所在的世界方块坐标。
    pub pos: BlockPos,
    /// 放置者编号（`0` 保留给系统，设备记录必须为非零）。
    pub owner: u64,
    /// 当前状态。
    pub state: AnchorState,
    /// 当前持有的加载票编号；`Expired` 与 `WaitingBudget` 状态下为 `None`。
    pub ticket_id: Option<u64>,
}

impl ChunkAnchor {
    /// 设备所在中心区块坐标。
    pub fn chunk(&self) -> ChunkPos {
        self.pos.chunk()
    }

    /// 构造用于查找的 [`AnchorKey`]。
    pub fn key(&self) -> AnchorKey {
        AnchorKey::new(self.dimension.clone(), self.pos)
    }

    /// 当前是否处于宽限到期计时中，若是则返回到期游戏毫秒。
    pub fn expires_at_ms(&self) -> Option<u64> {
        match self.state {
            AnchorState::Grace { unpowered_since_ms } => {
                Some(unpowered_since_ms.saturating_add(CHUNK_ANCHOR_GRACE_MS))
            }
            AnchorState::Powered | AnchorState::Expired | AnchorState::WaitingBudget { .. } => None,
        }
    }

    /// 在游戏时刻 `now_ms` 下还剩余多少断电宽限毫秒；非宽限态返回 `None`。
    pub fn remaining_grace_ms(&self, now_ms: u64) -> Option<u64> {
        self.expires_at_ms().map(|at| at.saturating_sub(now_ms))
    }

    /// 当前记录是否关联一张生效中的加载票。
    pub fn is_ticket_active(&self) -> bool {
        self.ticket_id.is_some()
    }

    /// 生成供客户端界面或服务端查询使用的只读视图。
    pub fn view(&self, now_ms: u64) -> ChunkAnchorView {
        ChunkAnchorView {
            dimension: self.dimension.clone(),
            pos: self.pos,
            owner: self.owner,
            state: self.state.clone(),
            ticket_id: self.ticket_id,
            remaining_grace_ms: self.remaining_grace_ms(now_ms),
        }
    }
}

/// 区块锚对外只读视图，供界面与命令层查询，不暴露内部可变状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChunkAnchorView {
    /// 所属维度稳定标识。
    pub dimension: String,
    /// 设备所在的世界方块坐标。
    pub pos: BlockPos,
    /// 放置者编号。
    pub owner: u64,
    /// 当前状态。
    pub state: AnchorState,
    /// 关联的加载票编号（无生效票时为 `None`）。
    pub ticket_id: Option<u64>,
    /// 宽限期内在查询时刻剩余的整数游戏毫秒。
    pub remaining_grace_ms: Option<u64>,
}

/// 一次状态推进中某台区块锚发生的可观察变化。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnchorChange {
    /// 发生变化的设备位置与维度。
    pub key: AnchorKey,
    /// 变化前的状态。
    pub before: AnchorState,
    /// 变化后的状态。
    pub after: AnchorState,
    /// 变化后关联的加载票编号。
    pub ticket_id: Option<u64>,
}

/// 区块锚操作或编解码失败原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AnchorError {
    /// 维度标识为空。
    EmptyDimension,
    /// 放置者编号为保留值 `0`。
    InvalidOwner,
    /// 设备坐标超出世界水平边界。
    OutOfBounds(BlockPos),
    /// 同维度同坐标已存在区块锚。
    AlreadyExists {
        /// 所属维度。
        dimension: String,
        /// 设备坐标。
        pos: BlockPos,
    },
    /// 找不到指定维度和坐标的区块锚。
    NotFound {
        /// 所属维度。
        dimension: String,
        /// 设备坐标。
        pos: BlockPos,
    },
    /// 加载票系统拒绝了开票请求（如预算已满或半径越界）。
    Ticket(TicketError),
    /// 存档字节损坏、版本不受支持或字段不变量不成立。
    Corrupt(String),
}

impl From<TicketError> for AnchorError {
    fn from(value: TicketError) -> Self {
        Self::Ticket(value)
    }
}

impl fmt::Display for AnchorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyDimension => write!(f, "区块锚维度标识不能为空"),
            Self::InvalidOwner => write!(f, "区块锚放置者编号不能为 0"),
            Self::OutOfBounds(p) => write!(f, "区块锚坐标越界：({}, {}, {})", p.x, p.y, p.z),
            Self::AlreadyExists { dimension, pos } => {
                write!(
                    f,
                    "维度 {dimension} 坐标 ({}, {}, {}) 已存在区块锚",
                    pos.x, pos.y, pos.z
                )
            }
            Self::NotFound { dimension, pos } => {
                write!(
                    f,
                    "维度 {dimension} 坐标 ({}, {}, {}) 不存在区块锚",
                    pos.x, pos.y, pos.z
                )
            }
            Self::Ticket(e) => write!(f, "{e}"),
            Self::Corrupt(msg) => write!(f, "区块锚存档损坏：{msg}"),
        }
    }
}

impl std::error::Error for AnchorError {}
