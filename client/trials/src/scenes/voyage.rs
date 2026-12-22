//! 远行舱去远外域采钨：家里搭好舱和收货箱，旁边各摆一个钻机和货运发射台的样子。

use super::{at, goto, id, put, stand};
use mw_play::VoxelGame;
use mw_voyage::capsule::{self, CONSOLE};
use mw_voyage::structures::{drill_layout, port_layout, CARGO_CONSOLE};
use mw_world::{BlockPos, BlockRegistry};

/// 在 `origin` 放下中心方块 `core`，再按相对位置放部件。
fn assemble(
    game: &mut VoxelGame,
    origin: BlockPos,
    core: &str,
    parts: Vec<([i32; 3], &'static str)>,
) -> Result<(), String> {
    for (offset, name) in parts.into_iter().chain([([0, 0, 0], core)]) {
        let cell = origin.offset(offset);
        let block = game.registry().lookup(name);
        let block = block.ok_or_else(|| format!("没有方块 {name}"))?;
        if game.block(cell).is_none() {
            goto(game, cell)?;
        }
        put(game, cell, block)?;
    }
    Ok(())
}

pub(crate) fn voyage(game: &mut VoxelGame) -> Result<(), String> {
    stand(game, 0, 0)?;
    let console = at(0, 1, -7);
    assemble(game, console, CONSOLE, capsule::layout())?;
    let chest = id(game, "chest")?;
    put(game, console.offset([1, 0, 0]), chest)?;
    // 样子：露头上立一台钻机，另一边是发射台。本土的它们不产东西。
    assemble(game, at(-8, 1, -8), "base:outcrop_tungsten", drill_layout())?;
    assemble(game, at(8, 1, -8), CARGO_CONSOLE, port_layout())?;
    stand(game, 0, 0)
}
