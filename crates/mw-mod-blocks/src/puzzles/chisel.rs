//! 裂纹墙、顶、地：带镐凿开后变成空位，不可复原。

use mw_items::tools_puzzle_vaults_later::Cracked;
use mw_world::{BlockAccess, BlockPos, BlockRegistry, World, AIR};

/// 三种裂纹表面的键。
pub const CRACKED: [&str; 3] = [
    "vault_wall_cracked",
    "vault_ceiling_cracked",
    "vault_floor_cracked",
];

/// 凿 `at` 处方块：是裂纹表面且 `has_pickaxe` 时换成空气并返回真。
pub fn chisel(world: &mut World, reg: &dyn BlockRegistry, at: BlockPos, has_pickaxe: bool) -> bool {
    let Some(id) = world.block(at) else {
        return false;
    };
    let Some(def) = reg.def(id) else {
        return false;
    };
    let is_cracked = CRACKED.iter().any(|k| def.name == format!("base:{k}"));
    if !is_cracked || !Cracked::new().chisel(has_pickaxe) {
        return false;
    }
    world.set_block_with(at, AIR, reg);
    true
}
