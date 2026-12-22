//! 创造模式的破坏规则：左键瞬间破坏，不掉落、不消耗；手持武器不破坏。

use crate::dropped::Dropped;
use crate::survival::{Mode, Survival};
use mw_player::FrameInput;

/// 物品标识里带 `sword` 的算剑类武器：拿着它左键不是破坏方块。
pub fn is_weapon(key: &str) -> bool {
    key.contains("sword")
}

/// 将物品定义里的工具规格转换为世界层挖掘工具参数。
pub(crate) fn mining_tool(spec: mw_items::ToolSpec) -> mw_world::MiningTool {
    let kind = match spec.kind {
        mw_items::ToolKind::Pickaxe => mw_world::ToolKind::Pickaxe,
        mw_items::ToolKind::Axe => mw_world::ToolKind::Axe,
        mw_items::ToolKind::Shovel => mw_world::ToolKind::Shovel,
        mw_items::ToolKind::Shears => mw_world::ToolKind::Shears,
    };
    mw_world::MiningTool {
        kind,
        tier: spec.tier,
        speed_pct: spec.speed_pct,
    }
}

/// 当前手持物品对应的挖掘工具；空手或手持的不是工具时为空。
pub fn held_mining_tool(s: &Survival<'_>) -> Option<mw_world::MiningTool> {
    let held = s.inv.held()?;
    s.items.get(held.item).tool.map(mining_tool)
}

/// 按当前模式和手持物品补全本帧输入里与破坏有关的字段。
pub(crate) fn prepare(input: &mut FrameInput, survival: Option<&Survival<'_>>) {
    let Some(s) = survival else {
        return;
    };
    let held = s.inv.held().map(|h| s.items.get(h.item));
    input.creative_break = s.mode == Mode::Creative;
    input.holds_weapon = held.is_some_and(|d| is_weapon(&d.key));
    input.held_tool = held.and_then(|d| d.tool).map(mining_tool);
}

/// 创造模式拆掉机器不还物品，只留下要洒在地上的流体。
pub(crate) fn discard_items(drops: Vec<Dropped>) -> Vec<Dropped> {
    drops
        .into_iter()
        .filter_map(|mut d| {
            d.items.clear();
            (!d.fluids.is_empty()).then_some(d)
        })
        .collect()
}
