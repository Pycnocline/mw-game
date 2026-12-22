//! 样板的外观核对：运转中的设备控制器应换上运转外观（`_lit`），见 `mw_world::glow`。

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
