//! 手持物相关核对：工具种类与档位、手持方块与放置对应。

use crate::base::keys::res_key;
use crate::base::BaseViews;
use mw_items::ToolKind as ItemTool;
use mw_mod_terrain::BreakSpec;
use mw_runtime::action::{Reject, ResKey};
use mw_sandbox::mapping::RENAMED;
use mw_world::{BlockId, ToolKind as WorldTool};

fn same_kind(have: ItemTool, need: WorldTool) -> bool {
    matches!(
        (have, need),
        (ItemTool::Pickaxe, WorldTool::Pickaxe)
            | (ItemTool::Axe, WorldTool::Axe)
            | (ItemTool::Shovel, WorldTool::Shovel)
    )
}

/// 权威手持是否满足方块的工具种类与最低档位。无门槛的方块徒手即可。
pub(crate) fn check_tool(
    views: &BaseViews<'_>,
    player: u64,
    spec: &BreakSpec,
) -> Result<(), Reject> {
    let Some(need) = spec.tool else {
        return Ok(());
    };
    if views.creative(player) {
        return Ok(());
    }
    let reg = views.player.registry();
    let have = views
        .held(player)
        .and_then(|s| reg.get(s.item).tool)
        .ok_or(Reject::WrongTool)?;
    if same_kind(have.kind, need) && have.tier >= spec.min_tier {
        Ok(())
    } else {
        Err(Reject::WrongTool)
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
