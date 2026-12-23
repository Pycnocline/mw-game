//! 小型发生器：一排发生器贴着线缆给析谐炉供电，燃料箱摆在各自前面，温差桩两侧是熔岩和水。

use crate::scenes::{at, id, stand};
use mw_items::ItemStack;
use mw_play::VoxelGame;
use mw_showcase::ctx::{put, settle};

/// 线缆所在的行；发生器在它前面一格，燃料箱再前一格。
const Z: i32 = -8;
/// 各发生器的横坐标、方块与燃料箱里的料。
const BURNERS: [(i32, &str, &str); 4] = [
    (-4, "ash_burner", "stone_powder"),
    (-2, "chaff_burner", "straw"),
    (0, "leaf_burner", "leaves"),
    (2, "compost_burner", "organic_waste"),
];

fn place(game: &mut VoxelGame, x: i32, z: i32, name: &str) -> Result<(), String> {
    let block = id(game, name)?;
    put(game, at(x, 1, z), block)
}

pub(crate) fn build(game: &mut VoxelGame) -> Result<(), String> {
    stand(game, 0, 0)?;
    for x in -6..=6 {
        place(game, x, Z, "cable")?;
    }
    for (x, block, fuel) in BURNERS {
        place(game, x, Z + 1, block)?;
        place(game, x, Z + 2, "chest")?;
        let chest = game.chest_at(at(x, 1, Z + 2)).ok_or("这一格不是箱子")?;
        let item = game
            .items()
            .id(fuel)
            .ok_or_else(|| format!("没有物品 {fuel}"))?;
        let mut chest = chest.write().map_err(|_| "箱子锁坏了".to_owned())?;
        chest.set_slot(0, Some(ItemStack::new(item, 64)));
    }
    // 温差桩：贴着线缆，左右各一格熔岩和水。
    place(game, 4, Z + 1, "lava")?;
    place(game, 6, Z + 1, "water")?;
    place(game, 5, Z + 1, "thermal_pile")?;
    // 耗电的一头：析谐炉，从临时燃料里析原木。
    place(game, 7, Z, "essence_furnace")?;
    stand(game, 7, Z + 3)?;
    crate::infusion::feed(game, at(7, 1, Z), "log", 32)?;
    settle(game, 40);
    stand(game, 0, Z + 6)
}
