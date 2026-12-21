//! 展示世界的外观核对：运转中的设备，控制器与线圈应换上运转外观（`_lit`），见 `mw_world::glow`。

use crate::ctx::put;
use crate::plants::{block, off};
use crate::reactors::{ENRICHED, FISSION, FUSION, PLASMA};
use mw_play::VoxelGame;
use mw_world::{BlockPos, BlockRegistry};

/// 运转中的设备控制器应换上运转外观（`_lit`），聚变环的环体段同样；见 `mw_world::glow`。
pub fn check(game: &mut VoxelGame, parts: &[(&str, BlockPos)]) -> Vec<String> {
    let name = |game: &VoxelGame, pos: BlockPos| {
        game.block(pos)
            .and_then(|id| game.registry().def(id).map(|d| d.name.clone()))
            .unwrap_or_default()
    };
    let mut lines = Vec::new();
    for &(label, pos) in parts {
        let n = name(game, pos);
        lines.push(if n.ends_with("_lit") {
            format!("ok {label}已换运转外观 {n}")
        } else {
            format!("FAIL {label}没有换运转外观（现为 {n}）")
        });
    }
    lines
}

/// 成形的设备控制器至少换上待机外观（`_ready` 或 `_lit`）：窑体出完料后可能已停下。
pub fn check_formed(game: &mut VoxelGame, parts: &[(&str, BlockPos)]) -> Vec<String> {
    parts
        .iter()
        .map(|&(label, pos)| {
            let n = game
                .block(pos)
                .and_then(|id| game.registry().def(id).map(|d| d.name.clone()))
                .unwrap_or_default();
            if n.ends_with("_ready") || n.ends_with("_lit") {
                format!("ok {label}已换成形外观 {n}")
            } else {
                format!("FAIL {label}没有换成形外观（现为 {n}）")
            }
        })
        .collect()
}

/// 反应堆分区里运转中的设备与聚变环的环体段。
pub fn check_reactors(game: &mut VoxelGame) -> Vec<String> {
    let parts = [
        ("富集燃料堆控制器", ENRICHED),
        ("等离子涡轮控制器", PLASMA),
        ("裂变堆芯控制器", FISSION),
        ("聚变环控制器", FUSION),
        ("聚变环环体段", off(FUSION, [-3, 0, 1])),
    ];
    check(game, &parts)
}

/// 裂变堆芯两侧墙上各嵌两扇观察窗。
pub fn fission_windows(game: &mut VoxelGame, o: BlockPos) -> Result<(), String> {
    windows(game, o, &[[3, 0, 2], [3, 0, 4], [-3, 0, 2], [-3, 0, 4]])
}

/// 在 `o` 的设备外壳上嵌几扇观察窗（`base:shell_window` 是外壳墙格的可选替身，不影响成形）。
pub fn windows(game: &mut VoxelGame, o: BlockPos, cells: &[[i32; 3]]) -> Result<(), String> {
    let id = block(game, "shell_window")?;
    for &d in cells {
        put(game, off(o, d), id)?;
    }
    Ok(())
}
