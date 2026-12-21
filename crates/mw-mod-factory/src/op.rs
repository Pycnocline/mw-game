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
    /// 设置管件：物品名是带类型前缀的文本（`filter:`、`list:` 等），件数固定为 1，不动任何库存。
    Configure,
}

impl Kind {
    /// 线上与日志里的一字节编码：0 放入、1 加燃料、2 取走、3 选配方、4 从输入口取回、5 使用方块、6 设置管件。
    pub fn code(self) -> u8 {
        match self {
            Self::Insert => 0,
            Self::Fuel => 1,
            Self::Take => 2,
            Self::Choose => 3,
            Self::Withdraw => 4,
            Self::Use => 5,
            Self::Configure => 6,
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
            6 => Self::Configure,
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

/// 入口过滤的前缀：`filter:<键>,<键>`，空名单清除过滤。
pub const FILTER_PREFIX: &str = "filter:";

/// 分拣名单的前缀：`list:<出口序号>:<键>,<键>`，空名单清除这个出口的名单。
pub const LIST_PREFIX: &str = "list:";

/// 汽轮机进汽阀的前缀：`valve:<毫升/秒>`，作用在汽轮机控制器上。
pub const VALVE_PREFIX: &str = "valve:";

/// 进汽阀的设置文本。
pub fn valve_item(ml_s: u64) -> String {
    format!("{VALVE_PREFIX}{ml_s}")
}

/// [`valve_item`] 的逆：不是这种编码或不是数为 `None`。
pub fn parse_valve(item: &str) -> Option<u64> {
    item.strip_prefix(VALVE_PREFIX)?.parse().ok()
}

/// 入口过滤的设置文本。
pub fn filter_item(keys: &[&str]) -> String {
    format!("{FILTER_PREFIX}{}", keys.join(","))
}

/// [`filter_item`] 的逆：不是这种编码为 `None`。
pub fn parse_filter(item: &str) -> Option<Vec<&str>> {
    Some(split_keys(item.strip_prefix(FILTER_PREFIX)?))
}

/// 分拣名单的设置文本。
pub fn list_item(exit: u8, keys: &[&str]) -> String {
    format!("{LIST_PREFIX}{exit}:{}", keys.join(","))
}

/// [`list_item`] 的逆：出口序号加物品键。不是这种编码或序号不是数为 `None`。
pub fn parse_list(item: &str) -> Option<(u8, Vec<&str>)> {
    let (exit, keys) = item.strip_prefix(LIST_PREFIX)?.split_once(':')?;
    Some((exit.parse().ok()?, split_keys(keys)))
}

/// 限量管的前缀：`limit:<上限>`，每种物品最多保有的件数，0 清除。
pub const LIMIT_PREFIX: &str = "limit:";

/// 传输节点的前缀：`node:<提速件数>`。
pub const NODE_PREFIX: &str = "node:";

/// 限量管的设置文本。
pub fn limit_item(cap: u32) -> String {
    format!("{LIMIT_PREFIX}{cap}")
}

/// [`limit_item`] 的逆：不是这种编码或不是数为 `None`。
pub fn parse_limit(item: &str) -> Option<u32> {
    item.strip_prefix(LIMIT_PREFIX)?.parse().ok()
}

/// 传输节点的设置文本。
pub fn node_item(kits: u8) -> String {
    format!("{NODE_PREFIX}{kits}")
}

/// [`node_item`] 的逆：不是这种编码或不是数为 `None`。
pub fn parse_node(item: &str) -> Option<u8> {
    item.strip_prefix(NODE_PREFIX)?.parse().ok()
}

/// 机器面件的前缀：`cover:<面>:<push|pull>:<级别>:<键>,<键>` 贴上或换掉，`cover:<面>:off` 取下。
pub const COVER_PREFIX: &str = "cover:";

/// 面件设置：面序号和要贴的件；`None` 表示取下。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoverSpec<'a> {
    /// 面序号，0 至 5（+x、-x、+y、-y、+z、-z）。
    pub face: u8,
    /// 要贴的推送件：是否从邻格拉入、级别、白名单物品键。
    pub set: Option<(bool, u8, Vec<&'a str>)>,
    /// 要贴的定量件：是否从邻格拉入、模式（`topup`、`exact`、`keep`）、件数、物品键。
    pub meter: Option<(bool, &'a str, u32, &'a str)>,
    /// 要贴的泵件：是否从邻格拉入、级别。
    pub pump: Option<(bool, u8)>,
}

/// 贴上一个推送件的设置文本。
pub fn cover_item(face: u8, pull: bool, tier: u8, keys: &[&str]) -> String {
    let dir = if pull { "pull" } else { "push" };
    format!("{COVER_PREFIX}{face}:{dir}:{tier}:{}", keys.join(","))
}

/// 贴上一个定量件的设置文本：`cover:<面>:meter:<push|pull>:<模式>:<件数>:<物品键>`。
pub fn cover_meter_item(face: u8, pull: bool, mode: &str, n: u32, key: &str) -> String {
    let dir = if pull { "pull" } else { "push" };
    format!("{COVER_PREFIX}{face}:meter:{dir}:{mode}:{n}:{key}")
}

/// 贴上一个泵件的设置文本：`cover:<面>:pump:<push|pull>:<级别>`。
pub fn cover_pump_item(face: u8, pull: bool, tier: u8) -> String {
    let dir = if pull { "pull" } else { "push" };
    format!("{COVER_PREFIX}{face}:pump:{dir}:{tier}")
}

/// 取下一个面上的面件的设置文本。
pub fn cover_off_item(face: u8) -> String {
    format!("{COVER_PREFIX}{face}:off")
}

/// [`cover_item`]、[`cover_off_item`] 的逆：不是这种编码为 `None`。
pub fn parse_cover(item: &str) -> Option<CoverSpec<'_>> {
    let rest = item.strip_prefix(COVER_PREFIX)?;
    if let Some((face, m)) = rest.split_once(":pump:") {
        let (dir, tier) = m.split_once(':')?;
        let pull = match dir {
            "pull" => true,
            "push" => false,
            _ => return None,
        };
        return Some(CoverSpec {
            face: face.parse().ok()?,
            set: None,
            meter: None,
            pump: Some((pull, tier.parse().ok()?)),
        });
    }
    if let Some((face, m)) = rest.split_once(":meter:") {
        let mut p = m.splitn(4, ':');
        let pull = match p.next()? {
            "pull" => true,
            "push" => false,
            _ => return None,
        };
        let (mode, n, key) = (p.next()?, p.next()?.parse().ok()?, p.next()?);
        return Some(CoverSpec {
            face: face.parse().ok()?,
            set: None,
            meter: Some((pull, mode, n, key)),
            pump: None,
        });
    }
    let mut it = rest.splitn(4, ':');
    let face = it.next()?.parse().ok()?;
    let set = match it.next()? {
        "off" => None,
        dir @ ("push" | "pull") => {
            let tier = it.next()?.parse().ok()?;
            Some((dir == "pull", tier, split_keys(it.next().unwrap_or(""))))
        }
        _ => return None,
    };
    Some(CoverSpec {
        face,
        set,
        meter: None,
        pump: None,
    })
}

fn split_keys(s: &str) -> Vec<&str> {
    s.split(',').filter(|k| !k.is_empty()).collect()
}
