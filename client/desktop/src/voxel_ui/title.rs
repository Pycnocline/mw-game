//! 窗口标题。

use mw_play::VoxelGame;
use mw_ui::i18n::tr;
use mw_world::{BlockPos, BlockRegistry};

/// 窗口标题：用方块对应物品的显示名（“箱子”“装配机”），没有对应物品才退回登记名。
pub(super) fn title(game: &VoxelGame, pos: BlockPos) -> String {
    let Some(block) = game.window_block(pos) else {
        return tr("desk.vui.container");
    };
    if let Some(item) = game.bindings().item_of(block) {
        return mw_ui::i18n::item_def_name(game.items().get(item));
    }
    game.registry()
        .def(block)
        .map_or_else(|| tr("desk.vui.container"), |d| d.name.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_player::FrameInput;
    use mw_stream::StreamConfig;

    /// 窗口标题要是玩家看得懂的名字，不是 `base:chest` 这样的登记名。
    #[test]
    fn window_titles_are_display_names_not_registry_names() {
        let cfg = StreamConfig {
            radius_h: 2,
            radius_v: 1,
            threads: 2,
            ..StreamConfig::default()
        };
        let mut g = VoxelGame::open(None, 2026, cfg).unwrap();
        for _ in 0..300 {
            g.frame(&FrameInput::default(), 0.016);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let feet = g.player().body.pos;
        let at = BlockPos::new(feet.x as i32 + 2, feet.y as i32 + 3, feet.z as i32);
        let names = [
            "base:chest",
            "base:furnace",
            #[cfg(feature = "factory")]
            "base:press",
            #[cfg(feature = "factory")]
            "base:assembler",
            #[cfg(feature = "factory")]
            "base:chest_vacuum",
        ];
        for name in names {
            g.set_block(at, g.registry().lookup(name).unwrap());
            let shown = title(&g, at);
            assert!(!shown.contains(':'), "{name} 的窗口标题是 {shown}");
            assert!(!shown.is_empty());
        }
    }
}
