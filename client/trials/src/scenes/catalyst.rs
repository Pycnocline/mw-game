//! 小型催化熔炉：成形、接电、备好料，进场就在做合金。

use super::{at, id, reach, stand};
use mw_play::VoxelGame;
use mw_showcase::ctx::{put, settle};

/// 控制器的位置：玩家正北，离地两格高。
const FORGE: [i32; 3] = [0, 3, -5];
/// 备几批料：每批钨锭 4、钛锭 4、镍锭 2、催化液 1,000 毫升。
const BATCHES: u32 = 4;

/// 一批的配料。
const INPUTS: [(&str, u32); 3] = [
    ("ingot_tungsten", 4),
    ("ingot_titanium", 4),
    ("ingot_nickel", 2),
];

/// 相对控制器摆放的方块；布局见结构蓝图。
const PARTS: &[([i32; 3], &str)] = &[
    ([0, 0, 0], "catalyst_forge_controller"),
    ([1, 0, 1], "catalyst_forge_shell"),
    ([1, 0, -1], "catalyst_forge_shell"),
    ([-1, 0, 1], "catalyst_forge_shell"),
    ([-1, 0, -1], "catalyst_forge_shell"),
    ([0, 0, -1], "catalyst_forge_shell"),
    ([0, 1, 0], "catalyst_forge_coil_t6"),
    ([0, 2, 0], "catalyst_converge_array"),
    ([-1, 0, 0], "catalyst_forge_item_in"),
    ([1, 0, 0], "catalyst_forge_item_out"),
    ([0, -1, 1], "catalyst_forge_catalyst_in"),
    ([0, -1, -1], "catalyst_forge_residue_out"),
    ([0, -1, 0], "catalyst_forge_energy_port_t6"),
    ([0, -2, 0], "cable_t5"),
    ([1, -2, 0], "cable_t5"),
    ([2, -2, 0], "creative_source"),
];

fn cell(d: [i32; 3]) -> mw_world::BlockPos {
    at(FORGE[0] + d[0], FORGE[1] + d[1], FORGE[2] + d[2])
}

pub(crate) fn catalyst(game: &mut VoxelGame) -> Result<(), String> {
    for &(d, name) in PARTS {
        let block = id(game, name)?;
        reach(game, cell(d))?;
        put(game, cell(d), block)?;
    }
    stand(game, 0, 0)?;
    settle(game, 10);
    let industry = game.industry().ok_or("工业未装配")?;
    let mut ids = Vec::new();
    for (key, n) in INPUTS {
        let item = industry.items().id(key).ok_or(format!("缺少物品 {key}"))?;
        ids.push((item.0, n * BATCHES));
    }
    let fluid = industry.shop.fluid_id("catalyst_fluid_t6");
    let fluid = fluid.ok_or("缺少催化液")?;
    let loaded = industry.with_machine(cell([-1, 0, 0]), |m| {
        ids.iter().all(|&(item, n)| m.input.insert(item, n) == n)
    });
    if loaded != Some(true) {
        return Err("锭没放进物品入口".into());
    }
    let filled = game
        .industry()
        .ok_or("工业未装配")?
        .with_machine(cell([0, -1, 1]), |m| {
            let mut tank = m.tanks_in[0].write().ok()?;
            tank.fill(fluid, 1000 * BATCHES).ok()
        });
    if filled.flatten() != Some(1000 * BATCHES) {
        return Err("催化液没灌进入口".into());
    }
    Ok(())
}
