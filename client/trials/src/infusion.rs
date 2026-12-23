//! 自动注谐：正前方一排析谐炉、注谐台、机械臂和箱子，后面是线缆和发电机，进场就在做共振晶。

use crate::scenes::{at, id, stand};
use mw_items::{ItemStack, PlayerInv};
use mw_play::{Mode, Survival, VoxelGame};
use mw_showcase::ctx::{put, settle};
use mw_world::BlockPos;

/// 这一排离出生点几格。
const Z: i32 = -6;

pub(crate) fn place(game: &mut VoxelGame, x: i32, z: i32, name: &str) -> Result<(), String> {
    let block = id(game, name)?;
    put(game, at(x, 1, z), block)
}

/// 从临时背包里向 `target` 处的设备交料。
pub(crate) fn feed(
    game: &mut VoxelGame,
    target: BlockPos,
    name: &str,
    n: u32,
) -> Result<(), String> {
    let (items, _) = mw_play::default_items().map_err(|e| e.to_string())?;
    let item = items.id(name).ok_or_else(|| format!("没有物品 {name}"))?;
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    inv.inv.set(0, Some(ItemStack::new(item, n)));
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    game.put_input(&mut s, target, name, n)
}

pub(crate) fn build(game: &mut VoxelGame) -> Result<(), String> {
    stand(game, 0, 0)?;
    // 一座析谐炉一次只烧一种料，两种谐质要两座：一座在注谐台左边，一座在它上面。
    place(game, -1, Z, "essence_furnace")?;
    place(game, 0, Z, "infusion_table_t1")?;
    let furnace = id(game, "essence_furnace")?;
    put(game, at(0, 2, Z), furnace)?;
    place(game, 1, Z, "infusion_arm_t1")?;
    place(game, 2, Z, "chest")?;
    for x in -2..=1 {
        place(game, x, Z - 1, "cable")?;
    }
    let cable = id(game, "cable")?;
    put(game, at(0, 2, Z - 1), cable)?;
    place(game, -2, Z - 2, "generator")?;
    settle(game, 10);
    let generator = at(-2, 1, Z - 2);
    let industry = game.industry().ok_or("没有工业系统")?;
    if industry.add_fuel(generator, "coal", 16) == 0 {
        return Err("发电机加不进煤".into());
    }
    let chest = game.chest_at(at(2, 1, Z)).ok_or("这一格不是箱子")?;
    {
        let mut chest = chest.write().map_err(|_| "箱子锁坏了".to_owned())?;
        for (slot, (name, n)) in [("quartz", 16), ("glass", 32)].into_iter().enumerate() {
            let item = game
                .items()
                .id(name)
                .ok_or_else(|| format!("没有物品 {name}"))?;
            chest.set_slot(slot, Some(ItemStack::new(item, n)));
        }
    }
    // 交料要够得着。
    stand(game, 0, Z + 3)?;
    feed(game, at(-1, 1, Z), "log", 8)?;
    feed(game, at(0, 2, Z), "iron_ingot", 8)?;
    // 让机械臂停在第一种配方上。
    let arm = at(1, 1, Z);
    let next = game
        .site_page_at(arm)
        .and_then(|p| p.actions.into_iter().find(|a| a.key == "arm_next"))
        .ok_or("机械臂没有页面")?;
    game.site_press(arm, &next)?;
    settle(game, 10);
    Ok(())
}
