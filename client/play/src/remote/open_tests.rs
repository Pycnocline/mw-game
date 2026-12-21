//! 联机右键开窗：箱子、工作台、可能的机器各有去处，普通方块没有。

use super::tests::remote;
use glam::IVec3;
use mw_player::UseAction;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos};

fn use_at(p: BlockPos) -> Option<UseAction> {
    Some(UseAction::Use(IVec3::new(p.x, p.y, p.z)))
}

#[test]
fn right_click_picks_the_window_by_block() {
    let mut game = remote();
    let id = |name: &str| game.registry.lookup(name).unwrap();
    let (chest, bench, stone) = (id("base:chest"), id("base:workbench"), id("base:stone"));
    let furnace = id("base:furnace");
    #[cfg(feature = "factory")]
    let press = id("base:press");
    let mut chunk = Chunk::default();
    let at = |x| BlockPos::new(x, 3, 3);
    chunk.set(at(1).local(), chest);
    chunk.set(at(2).local(), bench);
    chunk.set(at(3).local(), stone);
    chunk.set(at(5).local(), furnace);
    #[cfg(feature = "factory")]
    chunk.set(at(4).local(), press);
    game.apply_remote_chunk(ChunkPos::new(0, 0, 0), chunk);
    assert_eq!(game.pick_remote_window(use_at(at(1))).chest, Some(at(1)));
    assert!(game.pick_remote_window(use_at(at(2))).bench);
    let ask = game.pick_remote_window(use_at(at(5)));
    assert_eq!(ask.furnace, Some(at(5)));
    assert!(
        ask.chest.is_none() && ask.opened.is_none(),
        "熔炉不当作可能的机器"
    );
    let plain = game.pick_remote_window(use_at(at(3)));
    assert!(plain.chest.is_none() && !plain.bench && plain.opened.is_none());
    assert!(game.pick_remote_window(None).opened.is_none());
    #[cfg(feature = "factory")]
    assert_eq!(game.pick_remote_window(use_at(at(4))).opened, Some(at(4)));
}

#[cfg(feature = "factory")]
#[test]
fn right_clicking_a_tank_asks_for_its_column_and_is_not_a_machine() {
    let mut game = remote();
    let tank = game.registry.lookup("base:tank").unwrap();
    let mut chunk = Chunk::default();
    let at = BlockPos::new(2, 3, 3);
    chunk.set(at.local(), tank);
    game.apply_remote_chunk(ChunkPos::new(0, 0, 0), chunk);
    assert!(game.is_tank_at(at));
    let ask = game.pick_remote_window(use_at(at));
    assert_eq!(ask.tank, Some(at));
    assert!(ask.opened.is_none() && ask.chest.is_none());
    assert!(game.pick_remote_window(None).tank.is_none());
}
