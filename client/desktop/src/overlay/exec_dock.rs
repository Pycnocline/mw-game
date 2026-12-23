//! `/dock`：列出巨构停靠点；带序号时传送过去。联机版在服务端，编号规则一致。

use super::Overlay;
use mw_play::VoxelGame;
use mw_ui::i18n::{tr, tr_args};

impl Overlay {
    pub(super) fn dock_command(&mut self, pick: Option<u32>, creative: bool, game: &mut VoxelGame) {
        let docks = game.docks();
        let Some(n) = pick else {
            if docks.is_empty() {
                return self.say_ok(tr("desk.exec.dock_none"));
            }
            let lines: Vec<_> = docks
                .iter()
                .zip(1..)
                .map(|(d, n)| format!("{n}. {}", tr(d.name_key)))
                .collect();
            return self.say_ok(tr_args(
                "desk.exec.dock_list",
                &[("list", &lines.join(" · "))],
            ));
        };
        let Some(dock) = (n as usize).checked_sub(1).and_then(|i| docks.get(i)) else {
            return self.say_fail(tr("desk.exec.dock_none"));
        };
        let name = tr(dock.name_key);
        if game.visit_dock(dock, creative) {
            self.say_ok(tr_args("desk.map.dock_arrived", &[("name", &name)]));
        } else {
            self.say_fail(tr_args("desk.map.dock_refused", &[("name", &name)]));
        }
    }
}
