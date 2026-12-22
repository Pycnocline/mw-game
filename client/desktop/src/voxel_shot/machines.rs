//! 有立体造型的机器排成一排，四个朝向各摆一台，核对占格、朝向和线框。

use mw_play::VoxelGame;
use mw_world::{BlockPos, BlockRegistry, AIR};

/// 机器和它在这一排里的横向位置，相对玩家，往南数。
const ROW: &[(&str, i32)] = &[
    ("base:press", -11),
    ("base:press_t2", -9),
    ("base:crusher", -7),
    ("base:smelting_furnace_t1", -5),
    ("base:press_t3", -2),
    ("base:press_t4", 2),
    ("base:assembler_t4", 6),
    ("base:lathe_t3", 9),
    ("base:steam_engine_t2", 13),
];

/// 玩家朝南看：前一排正面朝着玩家，后一排依次转向。
pub(super) fn build(game: &mut VoxelGame) {
    let at = game.player().body.pos.floor().as_ivec3();
    let stone = game.registry().lookup("base:stone");
    for x in -14..=16 {
        for z in 0..=16 {
            for y in -1..=6 {
                let id = if y < 0 { stone } else { None };
                let pos = BlockPos::new(at.x + x, at.y + y, at.z + z);
                game.set_block(pos, id.unwrap_or(AIR));
            }
        }
    }
    for (i, (name, x)) in ROW.iter().enumerate() {
        let Some(id) = game.registry().lookup(name) else {
            eprintln!("没有方块 {name}");
            continue;
        };
        game.set_block(BlockPos::new(at.x + x, at.y, at.z + 7), id);
        let turned = game.registry().variant(id, (i % 3 + 1) as u8);
        let pos = BlockPos::new(at.x + x, at.y, at.z + 13);
        game.set_block(pos, turned.unwrap_or(id));
    }
}
