//! 蒸汽供电：取水机给砖砌锅炉进水，锅炉的蒸汽带蒸汽机，经线缆供一台粉碎机，余电进蓄电池。进场时炉子已经烧热。

use crate::infusion::{feed, place};
use crate::scenes::{at, id, stand};
use mw_play::VoxelGame;
use mw_showcase::ctx::{advance_ms, put, settle};

/// 锅炉控制器所在的行；炉身向玩家这边占三格。
const Z: i32 = -12;
/// 控制器的横坐标。
const X: i32 = -6;
/// 粉碎机的横坐标；旁边的蓄电池收余电。
const MILL: i32 = 0;

fn put_at(game: &mut VoxelGame, p: [i32; 3], name: &str) -> Result<(), String> {
    let block = id(game, name)?;
    put(game, at(p[0], p[1], p[2]), block)
}

/// 冷炉 100 秒升到满温，多走一会儿让蒸汽机和蓄电池进入状态。
const WARM_UP_MS: u64 = 130_000;

pub(crate) fn build(game: &mut VoxelGame) -> Result<(), String> {
    stand(game, 0, 0)?;
    // 炉身：三个火箱、三个水箱在中间一排。
    for dx in -1..=1 {
        for dz in 0..=2 {
            for y in 1..=2 {
                put_at(game, [X + dx, y, Z + dz], "shell_t1")?;
            }
        }
        put_at(game, [X + dx, 1, Z + 1], "boiler_firebox_t2")?;
        put_at(game, [X + dx, 2, Z + 1], "boiler_water_tank_t2")?;
    }
    put_at(game, [X, 1, Z], "boiler_brick_controller_t2")?;
    put_at(game, [X, 1, Z + 2], "port_item_in")?;
    put_at(game, [X - 1, 2, Z + 2], "port_fluid_in_t1")?;
    put_at(game, [X, 2, Z + 2], "port_fluid_out_t1")?;
    // 趁出汽管还没挡住进料口，先把煤放进去。
    settle(game, 20);
    stand(game, X, Z + 4)?;
    feed(game, at(X, 1, Z + 2), "coal", 64)?;
    // 进水：水口西面的管子接到取水机，取水机贴着一格用玻璃围住的水。
    put_at(game, [X - 2, 2, Z + 2], "fluid_pipe_t3")?;
    put_at(game, [X - 2, 1, Z + 2], "fluid_pipe_t3")?;
    for p in [
        [X - 3, 1, Z + 4],
        [X - 4, 1, Z + 3],
        [X - 2, 1, Z + 4],
        [X - 3, 1, Z + 2],
    ] {
        put_at(game, p, "glass")?;
    }
    put_at(game, [X - 3, 1, Z + 3], "water")?;
    put_at(game, [X - 2, 1, Z + 3], "water_pump_t0")?;
    // 出汽：管子向东接到蒸汽机。
    for x in X..=X + 3 {
        put_at(game, [x, 2, Z + 3], "fluid_pipe_t3")?;
    }
    put_at(game, [X + 3, 1, Z + 3], "steam_engine_t1")?;
    for x in X + 4..=MILL + 1 {
        put_at(game, [x, 1, Z + 3], "cable_t1")?;
    }
    place(game, MILL, Z + 4, "crusher")?;
    place(game, MILL + 1, Z + 4, "battery")?;
    settle(game, 20);
    advance_ms(game, WARM_UP_MS);
    // 烧热了再下料，进场时粉碎机才刚开工。
    stand(game, MILL, Z + 6)?;
    feed(game, at(MILL, 1, Z + 4), "copper_ore", 64)?;
    stand(game, -2, -3)
}
