//! 手持物相关核对：工具种类与档位、采集资格判定、手持方块与放置对应。

use crate::base::brk::BREAK_NO_DROP;
use crate::base::keys::res_key;
use crate::base::BaseViews;
use mw_items::ToolKind as ItemTool;
use mw_mod_terrain::BreakSpec;
use mw_runtime::action::{Reject, ResKey};
use mw_sandbox::mapping::RENAMED;
use mw_world::{can_harvest, BlockId, MiningTool, ToolKind as WorldTool};

/// 将物品定义里的工具类别转换为世界挖掘工具类别。
pub(crate) fn world_tool_kind(kind: ItemTool) -> WorldTool {
    match kind {
        ItemTool::Pickaxe => WorldTool::Pickaxe,
        ItemTool::Axe => WorldTool::Axe,
        ItemTool::Shovel => WorldTool::Shovel,
        ItemTool::Shears => WorldTool::Shears,
    }
}

/// 判断手持物品工具类别是否匹配目标方块要求的挖掘工具类别（含剪刀，供后续特殊工具规则复用）。
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn same_kind(have: ItemTool, need: WorldTool) -> bool {
    world_tool_kind(have) == need
}

/// 权威手持物对应的挖掘工具参数；空手或手持非工具返回 `None`。
pub(crate) fn held_mining_tool(views: &BaseViews<'_>, player: u64) -> Option<MiningTool> {
    let reg = views.player.registry();
    let spec = views.held(player).and_then(|s| reg.get(s.item).tool)?;
    Some(MiningTool {
        kind: world_tool_kind(spec.kind),
        tier: spec.tier,
        speed_pct: spec.speed_pct,
    })
}

/// 挖掘目标方块的采集结果分类（单机与服务端共用）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HarvestOutcome {
    /// 创造模式：允许破坏，无掉落、无工具磨损。
    Creative,
    /// 调用方请求只拆除不掉落（`BREAK_NO_DROP`）。
    NoDropRequested,
    /// 显式无掉落方块（优先于同名物品回退）。
    NoDropConfigured,
    /// 满足工具门槛（或无门槛）：允许产出。
    Harvest,
    /// 允许破坏，但工具种类不符或等级不足：照常破坏，无门槛掉落。
    NoDropWrongTool,
}

/// 依据真实手持物、目标方块规格、玩家模式和 `face` 判定此次挖掘的掉落资格。
///
/// `face` 无法绕过采集门槛或显式无掉落配置。
pub(crate) fn harvest_outcome(
    views: &BaseViews<'_>,
    player: u64,
    spec: &BreakSpec,
    face: u8,
) -> HarvestOutcome {
    if views.creative(player) {
        return HarvestOutcome::Creative;
    }
    if face == BREAK_NO_DROP {
        return HarvestOutcome::NoDropRequested;
    }
    if mw_sandbox::mapping::is_no_drop(&spec.name) {
        return HarvestOutcome::NoDropConfigured;
    }
    if can_harvest(spec.harvest_req(), held_mining_tool(views, player)) {
        HarvestOutcome::Harvest
    } else {
        HarvestOutcome::NoDropWrongTool
    }
}

/// 手持物对应的方块名：先查改名表里可放置的行，否则取 `base:` 加物品名。
fn block_name(item: &str) -> String {
    RENAMED
        .iter()
        .find(|(_, i, place)| *place && *i == item)
        .map_or_else(|| format!("base:{item}"), |(b, _, _)| (*b).to_owned())
}

/// 指定手持有的可放置方块：方块编号与手持物品键。0 主手，1 副手。
pub(crate) fn held_block(
    views: &BaseViews<'_>,
    player: u64,
    hand: u8,
) -> Result<(BlockId, ResKey), Reject> {
    if hand > 1 {
        return Err(Reject::Invalid("手编号无效"));
    }
    let stack = views.held_in(player, hand).ok_or(Reject::Missing)?;
    let reg = views.player.registry();
    let name = block_name(&reg.get(stack.item).key);
    let block = views
        .terrain
        .block_id(&name)
        .ok_or(Reject::Invalid("手持物不可放置"))?;
    Ok((block, res_key(reg, stack)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_kind_matches_all_tool_kinds_including_shears() {
        let pairs = [
            (ItemTool::Pickaxe, WorldTool::Pickaxe),
            (ItemTool::Axe, WorldTool::Axe),
            (ItemTool::Shovel, WorldTool::Shovel),
            (ItemTool::Shears, WorldTool::Shears),
        ];
        for (i, w) in pairs {
            assert!(same_kind(i, w));
            for (_, other) in pairs {
                if other != w {
                    assert!(!same_kind(i, other));
                }
            }
        }
    }
}
