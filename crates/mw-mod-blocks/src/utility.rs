//! 实用方块接线：升降台、弹跳垫与门铃。规则取自 `mw_items::tools_utility_blocks_later`。
//!
//! 升降台与弹跳垫只在玩家踩上去时起作用，由宿主按帧调用；门铃只发声。海绵右键吸走周围的水源，
//! 吸满换成湿海绵（末尾追加的方块，熔炉烘干复用）。滑翔翼只改下落与水平速度，液位显示板只是打开
//! 相邻储罐的页面，都在宿主里。保险箱与疗养垫需要容器归属和电网用电，暂未接。

use mw_items::tools_utility_blocks_later::{
    lift_target, sponge_soak, Lift, LIFT_MAX_SPAN, SPONGE_RADIUS,
};
use mw_world::Coord;
use mw_world::{coord, BlockAccess, BlockPos, BlockRegistry, World};

/// 升降台。
pub const LIFT_PAD: &str = "lift_pad";
/// 弹跳垫。
pub const BOUNCE_PAD: &str = "bounce_pad";
/// 门铃。
pub const DESK_BELL: &str = "desk_bell";

/// 干海绵。
pub const SPONGE: &str = "sponge";
/// 湿海绵，末尾追加。
pub const WET_SPONGE: &str = "wet_sponge";
/// 液位显示板。
pub const FLUID_GAUGE: &str = "fluid_gauge";
/// 海绵吸满的水源块数（待平衡）。
pub const SPONGE_CAPACITY: usize = 64;

/// 在 `at` 的干海绵吸水：半径内的水源换成空气，吸满时海绵换成湿海绵。那里不是干海绵，
/// 或周围没有水源时为 `None`。
pub fn soak(
    name_at: &dyn Fn(BlockPos) -> Option<String>,
    at: BlockPos,
) -> Option<Vec<(BlockPos, String)>> {
    if name_at(at)?.strip_prefix("base:") != Some(SPONGE) {
        return None;
    }
    let mut water = Vec::new();
    for x in at.x - coord(SPONGE_RADIUS)..=at.x + coord(SPONGE_RADIUS) {
        for y in at.y - coord(SPONGE_RADIUS)..=at.y + coord(SPONGE_RADIUS) {
            for z in at.z - coord(SPONGE_RADIUS)..=at.z + coord(SPONGE_RADIUS) {
                let source = name_at(BlockPos::new(x, y, z)).is_some_and(|n| n == "base:water");
                if source {
                    water.push((x, y, z));
                }
            }
        }
    }
    let done = sponge_soak((at.x, at.y, at.z), &water, SPONGE_CAPACITY);
    if done.taken.is_empty() {
        return None;
    }
    let mut writes: Vec<(BlockPos, String)> = done
        .taken
        .into_iter()
        .map(|(x, y, z)| (BlockPos::new(x, y, z), "base:air".to_owned()))
        .collect();
    if done.wet {
        writes.push((at, format!("base:{WET_SPONGE}")));
    }
    Some(writes)
}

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
pub fn lift_to(world: &World, reg: &dyn BlockRegistry, pad: BlockPos, dir: Lift) -> Option<Coord> {
    let ys: Vec<Coord> = (pad.y - coord(LIFT_MAX_SPAN)..=pad.y + coord(LIFT_MAX_SPAN))
        .filter(|&y| is_block(world, reg, BlockPos::new(pad.x, y, pad.z), LIFT_PAD))
        .collect();
    lift_target(&ys, pad.y, dir)
}
