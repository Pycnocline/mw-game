//! 实用方块接线：升降台、弹跳垫与门铃。规则取自 `mw_items::tools_utility_blocks_later`。
//!
//! 这些方块没有状态，也不追加编号：升降台与弹跳垫只在玩家踩上去时起作用，由宿主按帧调用；
//! 门铃只发声。保险箱、疗养垫、滑翔翼与海绵需要容器归属、电量、持握物品与湿海绵标识，暂未接；
//! 液位显示板在分片里登记成了流体而不是方块，没有可放置的方块，也暂未接。

use mw_items::tools_utility_blocks_later::{lift_target, Lift, LIFT_MAX_SPAN};
use mw_world::{BlockAccess, BlockPos, BlockRegistry, World};

/// 升降台。
pub const LIFT_PAD: &str = "lift_pad";
/// 弹跳垫。
pub const BOUNCE_PAD: &str = "bounce_pad";
/// 门铃。
pub const DESK_BELL: &str = "desk_bell";

fn is_block(world: &World, reg: &dyn BlockRegistry, at: BlockPos, key: &str) -> bool {
    world
        .block(at)
        .and_then(|id| reg.def(id))
        .is_some_and(|d| d.name.strip_prefix("base:") == Some(key))
}

/// 脚在格 `feet` 里时踩着的 `key` 方块：先看脚所在格（薄板），再看脚下一格。
pub fn pad_under(
    world: &World,
    reg: &dyn BlockRegistry,
    feet: BlockPos,
    key: &str,
) -> Option<BlockPos> {
    [feet, BlockPos::new(feet.x, feet.y - 1, feet.z)]
        .into_iter()
        .find(|&p| is_block(world, reg, p, key))
}

/// 从升降台 `pad` 出发按方向到达的另一块升降台的高度：同一纵列里最近的一块，相隔不超过
/// [`LIFT_MAX_SPAN`] 格；没有则 `None`。
pub fn lift_to(world: &World, reg: &dyn BlockRegistry, pad: BlockPos, dir: Lift) -> Option<i32> {
    let ys: Vec<i32> = (pad.y - LIFT_MAX_SPAN..=pad.y + LIFT_MAX_SPAN)
        .filter(|&y| is_block(world, reg, BlockPos::new(pad.x, y, pad.z), LIFT_PAD))
        .collect();
    lift_target(&ys, pad.y, dir)
}
