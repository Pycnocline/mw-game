//! `MW_DEMO=circuit`：在玩家南边搭一片正在运行的信号电路，核对元件外观、连线和通断的样子。

use mw_play::VoxelGame;
use mw_world::{BlockId, BlockPos, BlockRegistry};

/// 每行一条电路，自西向东排：`~` 是线，`/` 是拉开的拉杆，`o` 是灯，字母见 [`name`]。
/// 数字前缀的行是平面图里的 z，向南递增。
const PLAN: [&str; 11] = [
    "/~~d~~~~~o",
    "          ",
    "/~~g~~o   ",
    "/~b~x~~o  ",
    "          ",
    "~~~~~     ",
    "~i~D~~~o  ",
    "          ",
    "/~l~o c s ",
    "          ",
    "/~p~C~~o K",
];

fn name(c: char) -> Option<&'static str> {
    Some(match c {
        '~' => "signal_wire",
        'b' => "signal_wire_blue",
        '/' => "lever_on",
        'o' => "signal_lamp",
        'i' => "signal_inverter:west",
        'd' => "signal_delay_4:west",
        'D' => "signal_delay:west",
        'g' => "signal_gate:west",
        'x' => "signal_gate_xor:west",
        'l' => "signal_latch:west",
        'p' => "signal_pin:west",
        'C' => "signal_chip_on",
        'K' => "signal_chip",
        'c' => "signal_compare:west",
        's' => "signal_compare_subtract:west",
        _ => return None,
    })
}

pub(super) fn build(game: &mut VoxelGame) {
    let at = game.player().body.pos.floor().as_ivec3();
    let id = |n: &str| game.registry().lookup(&format!("base:{n}"));
    let floor = id("snow").unwrap_or(BlockId(0));
    let mut sets = Vec::new();
    for x in -8..=8 {
        for z in 1..18 {
            for y in -1..8 {
                let block = if y < 0 { floor } else { BlockId(0) };
                sets.push((BlockPos::new(at.x + x, at.y + y, at.z + z), block));
            }
        }
    }
    for (z, row) in PLAN.iter().enumerate() {
        for (x, c) in row.chars().enumerate() {
            if let Some(block) = name(c).and_then(id) {
                let (x, z) = (at.x - 5 + x as i32, at.z + 3 + z as i32);
                sets.push((BlockPos::new(x, at.y, z), block));
            }
        }
    }
    for (pos, block) in sets {
        game.set_block(pos, block);
    }
}
