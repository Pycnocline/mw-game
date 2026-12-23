//! 意图：一次窗口操作要对哪台机器、哪种物品、多少件做什么。

use mw_runtime::Coord;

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
    /// 原地换档：物品名是背包里更高档的同种机器，件数固定为 1；旧机器退回背包，库存与设置留着。
    Upgrade,
}

impl Kind {
    /// 线上与日志里的一字节编码：0 放入、1 加燃料、2 取走、3 选配方、4 从输入口取回、5 使用方块、6 设置管件、7 原地换档。
    pub fn code(self) -> u8 {
        match self {
            Self::Insert => 0,
            Self::Fuel => 1,
            Self::Take => 2,
            Self::Choose => 3,
            Self::Withdraw => 4,
            Self::Use => 5,
            Self::Configure => 6,
            Self::Upgrade => 7,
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
            7 => Self::Upgrade,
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
    pub pos: [Coord; 3],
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

/// 个体进出背包的请求前缀（[`Kind::Configure`]），后接页面按钮键。
pub const SPECIMEN_REQUEST: &str = "specimen:";

/// 个体差量的前缀：只由核对生成，不能作为客户端命令。
pub const SPECIMEN_LOG: &str = "specimen-op:";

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

/// 规则卡片的前缀：`rule:in:<规则>` 设入口，`rule:<出口序号>:<规则>` 设分拣出口。
/// 规则文本见 `mw-filter`。
pub const RULE_PREFIX: &str = "rule:";

/// 规则卡片的设置文本，`exit` 为 `None` 表示入口。
pub fn rule_item(exit: Option<u8>, rule: &str) -> String {
    match exit {
        Some(n) => format!("{RULE_PREFIX}{n}:{rule}"),
        None => format!("{RULE_PREFIX}in:{rule}"),
    }
}

/// [`rule_item`] 的逆：不是这种编码为 `None`。
pub fn parse_rule(item: &str) -> Option<(Option<u8>, &str)> {
    let (slot, rule) = item.strip_prefix(RULE_PREFIX)?.split_once(':')?;
    let exit = match slot {
        "in" => None,
        n => Some(n.parse().ok()?),
    };
    Some((exit, rule))
}

/// 储能阵列充电来源的前缀：`charge:any` 收全部来源，`charge:free` 只收富余的免费能量，作用在控制器上。
pub const CHARGE_PREFIX: &str = "charge:";

/// 充电来源的设置文本。
pub fn charge_item(any: bool) -> String {
    format!("{CHARGE_PREFIX}{}", if any { "any" } else { "free" })
}

/// [`charge_item`] 的逆：不是这种编码为 `None`。
pub fn parse_charge(item: &str) -> Option<bool> {
    match item.strip_prefix(CHARGE_PREFIX)? {
        "any" => Some(true),
        "free" => Some(false),
        _ => None,
    }
}

/// 厂房控制柜启停的前缀：`rig:on` 或 `rig:off`，作用在控制柜上。
pub const SWITCH_PREFIX: &str = "rig:";

/// 控制柜启停的设置文本。
pub fn switch_item(on: bool) -> String {
    format!("{SWITCH_PREFIX}{}", if on { "on" } else { "off" })
}

/// [`switch_item`] 的逆：不是这种编码为 `None`。
pub fn parse_switch(item: &str) -> Option<bool> {
    match item.strip_prefix(SWITCH_PREFIX)? {
        "on" => Some(true),
        "off" => Some(false),
        _ => None,
    }
}

/// 港口航线号的前缀：`lane:<号>`，0 是不通航，作用在调度台上。
pub const LANE_PREFIX: &str = "lane:";

/// 航线号的设置文本。
pub fn lane_item(route: u16) -> String {
    format!("{LANE_PREFIX}{route}")
}

/// [`lane_item`] 的逆：不是这种编码或不是数为 `None`。
pub fn parse_lane(item: &str) -> Option<u16> {
    item.strip_prefix(LANE_PREFIX)?.parse().ok()
}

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

/// 机器各面进出的前缀：`faces:<打包值>`，每个面两位，见 `mw_machine::Machine::faces`。
pub const FACES_PREFIX: &str = "faces:";

/// 各面进出的设置文本。
pub fn faces_item(faces: u16) -> String {
    format!("{FACES_PREFIX}{faces}")
}

/// [`faces_item`] 的逆：不是这种编码、不是数或超出六个面为 `None`。
pub fn parse_faces(item: &str) -> Option<u16> {
    let faces: u16 = item.strip_prefix(FACES_PREFIX)?.parse().ok()?;
    (faces <= 0x0fff).then_some(faces)
}

/// 机器名拆成同种与档位：`crusher_t3` 是 (`crusher`, 3)，没有后缀算第一档。
pub fn machine_tier(name: &str) -> (&str, u32) {
    let split = name.rsplit_once("_t");
    match split.and_then(|(base, n)| n.parse().ok().map(|n| (base, n))) {
        Some(found) => found,
        None => (name, 1),
    }
}

/// [`machine_tier`] 的逆。
pub fn tier_name(family: &str, tier: u32) -> String {
    match tier {
        1 => family.to_owned(),
        n => format!("{family}_t{n}"),
    }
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

fn split_keys(s: &str) -> Vec<&str> {
    s.split(',').filter(|k| !k.is_empty()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiers_are_read_from_the_suffix() {
        assert_eq!(machine_tier("base:crusher"), ("base:crusher", 1));
        assert_eq!(machine_tier("base:crusher_t3"), ("base:crusher", 3));
        assert_eq!(machine_tier("base:bee_tray"), ("base:bee_tray", 1));
        assert_eq!(tier_name("crusher", 2), "crusher_t2");
    }
}
