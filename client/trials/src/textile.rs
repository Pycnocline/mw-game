//! 织物装备：缝纫台缝工装；富集台贴着析谐炉取刚出矿晶，旁边一台粉碎机。

use crate::scenes::{at, id, stand};
use mw_items::{ItemStack, PlayerInv};
use mw_play::{Mode, Survival, VoxelGame};
use mw_showcase::ctx::{put, settle};

/// 这一排离出生点几格。
const Z: i32 = -4;

pub(crate) fn build(game: &mut VoxelGame) -> Result<(), String> {
    stand(game, 0, 0)?;
    let furnace = id(game, "essence_furnace")?;
    let enrich = id(game, "enrich_table")?;
    put(game, at(0, 1, Z), enrich)?;
    put(game, at(-1, 1, Z), furnace)?;
    let sewing = id(game, "sewing_table")?;
    put(game, at(3, 1, Z), sewing)?;
    let crusher = id(game, "crusher")?;
    put(game, at(1, 1, Z - 1), crusher)?;
    let cable = id(game, "cable")?;
    for x in -2..=0 {
        put(game, at(x, 1, Z - 1), cable)?;
    }
    for x in 0..=1 {
        put(game, at(x, 1, Z - 2), cable)?;
    }
    let generator = id(game, "generator")?;
    put(game, at(-2, 1, Z - 2), generator)?;
    put(game, at(-1, 1, Z - 2), cable)?;
    settle(game, 10);
    let industry = game.industry().ok_or("没有工业系统")?;
    if industry.add_fuel(at(-2, 1, Z - 2), "coal", 16) == 0 {
        return Err("发电机加不进煤".into());
    }
    // 交料要够得着。
    stand(game, -1, Z + 3)?;
    let (items, _) = mw_play::default_items().map_err(|e| e.to_string())?;
    let ingot = items.id("iron_ingot").ok_or("没有物品 iron_ingot")?;
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    inv.inv.set(0, Some(ItemStack::new(ingot, 16)));
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    game.put_input(&mut s, at(-1, 1, Z), "iron_ingot", 16)?;
    stand(game, 0, 0)?;
    settle(game, 10);
    Ok(())
}
