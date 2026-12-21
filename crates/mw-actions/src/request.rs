//! 请求、操作载荷与执行结果。

use mw_runtime::action::{Ledger, Pin, Scope};

/// 背包点选类操作，载荷对应命令表的 `Inv`。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvOp {
    /// 操作种类：点选、拖放、快速移动、选中格。
    pub kind: u8,
    /// 主槽位。
    pub slot: u16,
    /// 目标槽位。
    pub slot2: u16,
    /// 鼠标键。
    pub button: u8,
}

/// 箱包互转，载荷对应命令表的 `Container`。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContainerOp {
    /// 转移方向与方式。
    pub kind: u8,
    /// 槽位。
    pub slot: u16,
    /// 数量。
    pub count: u32,
}

/// 玩家操作。位姿与手持不在其中，以服务端权威状态为准。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// 挖掘方块。
    Break {
        /// 方块坐标。
        pos: [i32; 3],
        /// 命中面（0 到 5）；`BREAK_NO_DROP` 只拆除不产出，`BREAK_TO_GROUND` 掉落落在地上。
        face: u8,
    },
    /// 使用手持物或方块：放置、开门、开箱。
    UseBlock {
        /// 被点击的方块坐标。
        pos: [i32; 3],
        /// 命中面。
        face: u8,
        /// 使用的手。
        hand: u8,
        /// 放置环境编码，见 `mw_world::Placement::to_code`；`LOOK_NONE` 表示按手持方块原样放。
        look: u8,
    },
    /// 拾取地面掉落。
    Pickup {
        /// 掉落编号。
        drop_id: u64,
    },
    /// 背包槽位操作。
    Inv(InvOp),
    /// 箱包互转。
    Container {
        /// 容器方块坐标。
        pos: [i32; 3],
        /// 转移细节。
        op: ContainerOp,
    },
    /// 创造物品栏取物，只有创造模式能用。
    Palette {
        /// 物品表序号；垃圾格操作不用。
        item: u32,
        /// 按键：0 左键、1 右键、2 放进背包、3 垃圾格、4 取满。
        button: u8,
    },
    /// 合成格取成品。
    Craft {
        /// 合成格边长，2（随身）或 3（工作台）。
        dim: u8,
        /// 0 做一份放到光标，1 反复做直到背包放不下。
        mode: u8,
    },
    /// 丢出：从手持格或光标上的堆里丢出 `count` 件。
    Throw {
        /// 来源：0 手持格，1 光标（见 `base::throw`）。
        from: u8,
        /// 丢出件数，至少 1。
        count: u32,
        /// 丢出方向的水平角与俯仰角，见 `encode_aim`。
        aim: [u16; 2],
    },
}

/// 操作种类，用于查操作表。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OpKind {
    /// 挖掘。
    Break,
    /// 使用方块。
    UseBlock,
    /// 拾取。
    Pickup,
    /// 背包操作。
    Inv,
    /// 箱包互转。
    Container,
    /// 确认弃置或取回，限专用方块。
    Disposal,
    /// 丢出。
    Throw,
    /// 创造物品栏取物。
    Palette,
    /// 合成格取成品。
    Craft,
}

impl Action {
    /// 操作种类。
    pub fn kind(&self) -> OpKind {
        match self {
            Self::Break { .. } => OpKind::Break,
            Self::UseBlock { .. } => OpKind::UseBlock,
            Self::Pickup { .. } => OpKind::Pickup,
            Self::Inv(_) => OpKind::Inv,
            Self::Container { op, .. } if crate::base::disposal::handles(op.kind) => {
                OpKind::Disposal
            }
            Self::Container { .. } => OpKind::Container,
            Self::Throw { .. } => OpKind::Throw,
            Self::Palette { .. } => OpKind::Palette,
            Self::Craft { .. } => OpKind::Craft,
        }
    }
}

/// 一次操作请求。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    /// 发起的玩家编号。
    pub player: u64,
    /// 玩家的操作序号，幂等键的一部分。
    pub op: u64,
    /// 游戏毫秒，由宿主传入。
    pub now_ms: u64,
    /// 到达队列的序号，决定同刻请求的先后。
    pub seq: u64,
    /// 操作本体。
    pub action: Action,
    /// 客户端预期的修订，核对时必须仍与当前一致。
    pub expect: Vec<Pin>,
}

/// 需要先落盘再回复的跨分片交接类别，对应交接日志的 `handoff` 字段。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandoffKind {
    /// 拾取。
    Pickup,
    /// 拆除带内容的容器。
    BreakContainer,
    /// 箱包互转。
    ContainerTransfer,
    /// 遗物。
    Relic,
}

/// 核对与应用通过后的结果。`S` 是宿主的暂存差量集合。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outcome<S> {
    /// 各域暂存差量，提交时按操作表顺序调各域 `commit`。
    pub stages: S,
    /// 合并后的守恒账，供日志与全局核账。
    pub ledger: Ledger,
    /// 提交前各作用域的修订，按作用域升序。
    pub pins: Vec<Pin>,
    /// 被写入的作用域，升序，用于标脏。
    pub touched: Vec<Scope>,
    /// 回执输出，原号重试得到同样的字节。
    pub output: Vec<u8>,
    /// 交接类别；`None` 表示普通操作。
    pub handoff: Option<HandoffKind>,
}
