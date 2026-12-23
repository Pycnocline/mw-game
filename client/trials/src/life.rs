//! 生命谐质祭坛：生质反应釜贴着二级祭坛核心，符文摆在核心周围，进场就在灌空白符文。

use crate::infusion::{feed, place};
use crate::scenes::{at, stand};
use mw_play::VoxelGame;
use mw_showcase::ctx::settle;

/// 核心离出生点几格。
const Z: i32 = -5;

pub(crate) fn build(game: &mut VoxelGame) -> Result<(), String> {
    stand(game, 0, 0)?;
    place(game, 0, Z, "life_altar_core_t2")?;
    place(game, -1, Z, "life_reactor")?;
    for x in -1..=1 {
        place(game, x, Z - 1, "life_altar_rune_capacity")?;
    }
    place(game, 1, Z, "life_altar_rune_speed")?;
    settle(game, 10);
    // 交料要够得着。
    stand(game, 0, Z + 3)?;
    feed(game, at(-1, 1, Z), "organic_waste", 64)?;
    feed(game, at(0, 1, Z), "stone", 8)?;
    settle(game, 10);
    let core = at(0, 1, Z);
    let infuse = game
        .site_page_at(core)
        .and_then(|p| p.actions.into_iter().find(|a| a.key == "life_rune_blank"))
        .ok_or("祭坛核心没有灌注按钮")?;
    game.site_press(core, &infuse)?;
    settle(game, 10);
    Ok(())
}
