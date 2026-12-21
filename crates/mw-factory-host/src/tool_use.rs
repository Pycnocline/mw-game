//! 通用的“手持工具对方块使用”钩子：手持物品加目标方块，回答有没有效果、是什么效果。
//!
//! 与 [`crate::UseHandler`] 不同，这里要看手里拿的是什么，而效果落在地形与背包上，不在工厂域里。
//! 所以本钩子只做判断：单机客户端与服务端问同一个 [`tool_use`]，再各自把效果交给已有的动作请求
//! 执行，触达、领地权限、掉落与日志重放都沿用那一套。以后的手持工具在 `TOOLS` 表里加一项。

/// 手持工具对方块使用的效果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolEffect {
    /// 按挖掘规则拆掉目标格：方块掉落进背包或落地。
    Dismantle,
}

/// 线缆钳的物品键。
pub const CABLE_CUTTER: &str = "cable_cutter";

/// 一件工具的判断：参数是物品键与目标方块名。
type Tool = fn(&str, &str) -> Option<ToolEffect>;

const TOOLS: &[Tool] = &[cable_cutter];

/// 线缆钳只认电缆：`base:cable` 与各档 `base:cable_tN`。拆掉一格后网络自行重建，两侧分开。
fn cable_cutter(item: &str, block: &str) -> Option<ToolEffect> {
    let cable = block.strip_prefix("base:cable").is_some_and(|rest| {
        rest.is_empty()
            || rest
                .strip_prefix("_t")
                .is_some_and(|tier| tier.parse::<u8>().is_ok())
    });
    (item == CABLE_CUTTER && cable).then_some(ToolEffect::Dismantle)
}

/// 手持 `item`（物品键）对 `block`（带 `base:` 前缀的方块名）使用的效果；没有效果为 `None`。
pub fn tool_use(item: &str, block: &str) -> Option<ToolEffect> {
    TOOLS.iter().find_map(|tool| tool(item, block))
}
