//! 熔星炉部件的生存配方要真的进游戏载入的配方表，只查配方常量表查不出漏装。
#![cfg(feature = "factory")]

use mw_content::endgame_forge_recipes::FORGE_RECIPES;
use mw_play::VoxelGame;

#[test]
fn every_forge_recipe_is_loaded_into_the_game() {
    let game = VoxelGame::open_with(&Default::default(), None, 7, Default::default()).unwrap();
    let missing: Vec<&str> = FORGE_RECIPES
        .iter()
        .filter(|&&(made, count, _)| {
            let id = game.items().id(made);
            !game.recipes().all().iter().any(|r| {
                r.station == "assembler"
                    && Some(r.output.item) == id
                    && u64::from(r.output.count) == count
            })
        })
        .map(|r| r.0)
        .collect();
    assert!(missing.is_empty(), "没有载入的配方：{missing:?}");
    let controller = game.items().id("star_forge_core_controller");
    assert!(game
        .recipes()
        .all()
        .iter()
        .any(|r| Some(r.output.item) == controller));
}
