//! 意图：一次窗口操作要对哪台机器、哪种物品、多少件做什么。

/// 操作种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// 往机器输入口放入物品。
    Insert,
    /// 往发电机油箱加燃料。
    Fuel,
    /// 从机器输出口取出物品。
    Take,
}

impl Kind {
    /// 线上与日志里的一字节编码：0 放入、1 加燃料、2 取走。
    pub fn code(self) -> u8 {
        match self {
            Self::Insert => 0,
            Self::Fuel => 1,
            Self::Take => 2,
        }
    }

    /// 按一字节编码还原种类，未知编码为 `None`。
    pub fn from_code(code: u8) -> Option<Self> {
        Some(match code {
            0 => Self::Insert,
            1 => Self::Fuel,
            2 => Self::Take,
            _ => return None,
        })
    }
}

/// 一次操作：种类、机器方块坐标、物品名、请求件数。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FactoryOp {
    /// 种类。
    pub kind: Kind,
    /// 机器（或发电机）的方块坐标。
    pub pos: [i32; 3],
    /// 稳定物品名，不带命名空间前缀的差异由宿主处理。
    pub item: String,
    /// 请求件数，实际件数按空位或库存截断。
    pub n: u32,
}

/// 域意图：预期工厂修订加一次操作。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Intent {
    /// 请求方读到的工厂修订；`None` 表示不核对。
    pub expect_rev: Option<u64>,
    /// 操作。
    pub op: FactoryOp,
}
