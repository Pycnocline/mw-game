//! 库网和传动的场景：左手边是库网（外接口、盘、无线接入点），正前方是一条传送带产线，
//! 右手边是采石机。都已经接好，进场就在动。

use crate::scenes::{at, id, stand};
use mw_items::ItemStack;
use mw_play::{disk_for, VoxelGame};
use mw_showcase::ctx::{put, settle};

/// 摆一格。名字可以带朝向后缀。
fn place(game: &mut VoxelGame, x: i32, y: i32, z: i32, name: &str) -> Result<(), String> {
    let block = id(game, name)?;
    put(game, at(x, y, z), block)
}

fn stock(game: &mut VoxelGame, x: i32, y: i32, z: i32, goods: &[&str]) -> Result<(), String> {
    let chest = game.chest_at(at(x, y, z)).ok_or("这一格不是箱子")?;
    let mut chest = chest.write().map_err(|_| "箱子锁坏了".to_owned())?;
    for (slot, key) in goods.iter().enumerate() {
        let item = game
            .items()
            .id(key)
            .ok_or_else(|| format!("没有物品 {key}"))?;
        chest.set_slot(slot, Some(ItemStack::new(item, 64)));
    }
    Ok(())
}

/// 终端、驱动器、外接口和箱子、无线接入点，一排接在一条线缆上。
fn network(game: &mut VoxelGame) -> Result<(), String> {
    for x in -7..=-3 {
        place(game, x, 1, -7, "vault_line_light")?;
    }
    place(game, -3, 1, -6, "vault_term_craft")?;
    place(game, -4, 1, -6, "vault_rack")?;
    place(game, -5, 1, -6, "vault_port_ext")?;
    place(game, -5, 1, -5, "chest")?;
    place(game, -7, 1, -6, "vault_wireless_point")?;
    // 线缆背面：库存信号口经信号线点灯。
    place(game, -4, 1, -8, "vault_port_signal")?;
    place(game, -4, 1, -9, "signal_wire")?;
    place(game, -4, 1, -10, "signal_lamp")?;
    settle(game, 10);
    let rack = at(-4, 1, -6);
    let disk = disk_for("vault_disk_1").ok_or("没有这种盘")?;
    let vault = game.vault().ok_or("库网没有启用")?;
    vault
        .racks()
        .insert(rack, 0, disk)
        .map_err(|_| "盘插不进去".to_owned())?;
    let cobble = game.items().id("cobble").ok_or("没有物品 cobble")?;
    let port = at(-4, 1, -8);
    let vault = game.vault().ok_or("库网没有启用")?;
    vault.use_port(port, "base:vault_port_signal", Some(cobble));
    // 盘里先存一些：标题栏看得到磁盘占用，从盘架里拔出盘，这部分就从终端里消失。
    let term = at(-3, 1, -6);
    for (key, n) in [("plank", 256), ("dirt", 128), ("iron_ingot", 40)] {
        let item = game
            .items()
            .id(key)
            .ok_or_else(|| format!("没有物品 {key}"))?;
        if game.vault_put_item(term, item.0, n) != n {
            return Err(format!("{key} 没能存进盘里"));
        }
    }
    stock(game, -5, 1, -5, &["cobble", "torch"])
}

/// 箱子、机械臂、三格传送带、机械臂、箱子，风车挨着传送带带动。
fn belt(game: &mut VoxelGame) -> Result<(), String> {
    let line = [
        "chest",
        "robot_arm:west",
        "conveyor:west",
        "conveyor:west",
        "conveyor:west",
        "robot_arm:west",
        "chest",
    ];
    for (x, name) in (-1..).zip(line) {
        place(game, x, 1, -9, name)?;
    }
    place(game, 2, 1, -10, "wind_hub")?;
    settle(game, 10);
    stock(
        game,
        -1,
        1,
        -9,
        &["plank", "copper_ingot", "iron_ingot", "cobble"],
    )
}

/// 采石机往西边的箱子里放货，风车挨着它。
fn quarry(game: &mut VoxelGame) -> Result<(), String> {
    place(game, 8, 1, -6, "quarry:east")?;
    place(game, 7, 1, -6, "chest")?;
    place(game, 8, 1, -7, "wind_hub")?;
    settle(game, 10);
    Ok(())
}

pub(crate) fn storage(game: &mut VoxelGame) -> Result<(), String> {
    stand(game, 0, 0)?;
    // 铺一层石板当地面，草不挡视线；采石机往下挖的也是它。
    let floor = id(game, "stone")?;
    for x in -10..=12 {
        for z in -12..=1 {
            put(game, at(x, 0, z), floor)?;
        }
    }
    network(game)?;
    belt(game)?;
    quarry(game)?;
    stand(game, 0, 0)
}
