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
    /// 把输入口里的物品取回背包。
    Withdraw,
    /// 给机器指定配方：物品名是 [`recipe_item`] 的编码，件数固定为 1，不动任何库存。
    Choose,
    /// 使用方块（右键转动之类）：物品名固定为 [`USE_ITEM`]，件数固定为 1，不动任何库存。
    Use,
}

impl Kind {
    /// 线上与日志里的一字节编码：0 放入、1 加燃料、2 取走、3 选配方、4 从输入口取回、5 使用方块。
    pub fn code(self) -> u8 {
        match self {
            Self::Insert => 0,
            Self::Fuel => 1,
            Self::Take => 2,
            Self::Choose => 3,
            Self::Withdraw => 4,
            Self::Use => 5,
        }
    }

    /// 按一字节编码还原种类，未知编码为 `None`。
    pub fn from_code(code: u8) -> Option<Self> {
        Some(match code {
            0 => Self::Insert,
            1 => Self::Fuel,
            2 => Self::Take,
            3 => Self::Choose,
            4 => Self::Withdraw,
            5 => Self::Use,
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

/// 使用方块操作的物品名。
pub const USE_ITEM: &str = "use";

/// 选配方操作的物品名：`recipe:<配方编号>`，`None`（按库存自动选）为 `recipe:auto`。
pub fn recipe_item(choice: Option<u32>) -> String {
    choice.map_or_else(|| "recipe:auto".to_owned(), |id| format!("recipe:{id}"))
}

/// [`recipe_item`] 的逆：不是这种编码为 `None`，否则给出选择（`Some(None)` 为自动）。
pub fn parse_recipe(item: &str) -> Option<Option<u32>> {
    match item.strip_prefix("recipe:")? {
        "auto" => Some(None),
        id => id.parse().ok().map(Some),
    }
}
