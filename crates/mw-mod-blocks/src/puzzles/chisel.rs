//! 裂纹墙、顶、地：带镐凿开后变成空位，不可复原。

use mw_items::tools_puzzle_vaults_later::Cracked;
use mw_world::{BlockAccess, BlockPos, BlockRegistry, World, AIR};

/// 三种裂纹表面的键。
pub const CRACKED: [&str; 3] = [
    "vault_wall_cracked",
    "vault_ceiling_cracked",
    "vault_floor_cracked",
];

/// 名为 `name` 的方块用手里的工具能否凿开。
pub(crate) fn plan_chisel(name: &str, has_pickaxe: bool) -> bool {
    CRACKED.iter().any(|k| name == format!("base:{k}")) && Cracked::new().chisel(has_pickaxe)
}

/// 凿 `at` 处方块：是裂纹表面且 `has_pickaxe` 时换成空气并返回真。
pub fn chisel(world: &mut World, reg: &dyn BlockRegistry, at: BlockPos, has_pickaxe: bool) -> bool {
    let cracked = world
        .block(at)
        .and_then(|id| reg.def(id))
        .is_some_and(|d| plan_chisel(&d.name, has_pickaxe));
    if cracked {
        world.set_block_with(at, AIR, reg);
    }
    cracked
}
