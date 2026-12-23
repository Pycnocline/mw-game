//! 谐导棒：两座析谐炉贴着充谐台出刚和流，手里的材料够做修补和催长两种棒头。

use crate::scenes::{at, id, stand};
use mw_items::{ItemStack, PlayerInv};
use mw_play::{Mode, Survival, VoxelGame};
use mw_showcase::ctx::{put, settle};

/// 这一排离出生点几格。
const Z: i32 = -4;

pub(crate) fn build(game: &mut VoxelGame) -> Result<(), String> {
    stand(game, 0, 0)?;
    let furnace = id(game, "essence_furnace")?;
    let charger = id(game, "essence_charger")?;
    put(game, at(0, 1, Z), charger)?;
    for x in [-1, 1] {
        put(game, at(x, 1, Z), furnace)?;
    }
    let cable = id(game, "cable")?;
    for x in -2..=1 {
        put(game, at(x, 1, Z - 1), cable)?;
    }
    let generator = id(game, "generator")?;
    put(game, at(-2, 1, Z - 2), generator)?;
    settle(game, 10);
    let industry = game.industry().ok_or("没有工业系统")?;
    if industry.add_fuel(at(-2, 1, Z - 2), "coal", 16) == 0 {
        return Err("发电机加不进煤".into());
    }
    // 交料要够得着。
    stand(game, 0, Z + 3)?;
    let (items, _) = mw_play::default_items().map_err(|e| e.to_string())?;
    for (x, name) in [(-1, "log"), (1, "iron_ingot")] {
        let item = items.id(name).ok_or_else(|| format!("没有物品 {name}"))?;
        let mut inv = PlayerInv::new();
        inv.sync(&items);
        inv.inv.set(0, Some(ItemStack::new(item, 8)));
        let mut s = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Survival,
        };
        game.put_input(&mut s, at(x, 1, Z), name, 8)?;
    }
    settle(game, 10);
    Ok(())
}
