//! 厂房图纸页：从终端页面点一张图纸，先看还缺哪些方块，再一键搭或派飞行机搭。
//! 清单单机联机都由本机照图纸算；联机开工时服务端再算一遍。

use super::site::OpenSite;
use super::structure::layers;
use super::VoxelUi;
use mw_play::{CellState, PlanSheet, VoxelGame};
use mw_ui::i18n::{tr, tr_args};
use mw_world::BlockPos;

/// 清单页上开工按钮的键：前缀、转几个直角、图纸的稳定键。
const RAISE: &str = "raise_";

fn raise_key(turn: u8, id: &str) -> String {
    format!("{RAISE}{turn}_{id}")
}

fn parse_raise(key: &str) -> Option<(u8, &str)> {
    let (turn, id) = key.strip_prefix(RAISE)?.split_once('_')?;
    Some((turn.parse().ok()?, id))
}

impl VoxelUi {
    /// 打开图纸 `id` 的清单；厂房朝玩家此刻面对的方向铺。
    pub(super) fn open_print(&mut self, game: &VoxelGame, pos: BlockPos, id: &str) {
        let turn = game.hall_turn();
        let Some(plan) = game.hall_plan(pos, id, turn) else {
            return;
        };
        let button = if self.creative() {
            "desk.vui.structure.build"
        } else {
            "desk.vui.structure.haul"
        };
        // 逐层图太长，厂房只画一张平面图：墙在哪、哪台设备占多大。
        let mut sheet = PlanSheet::new(&plan.cells);
        sheet.cells.clear();
        let mut floor = plan.floor(game.registry());
        // 终端不在清单里，补成控制器那一格。
        floor.push((BlockPos::new(pos.x, 0, pos.z), CellState::Present));
        let mut drawing = layers(&floor, BlockPos::new(pos.x, 0, pos.z));
        for layer in &mut drawing {
            layer.label = tr("desk.vui.print.floor");
        }
        self.show_plan(game, pos, &sheet, drawing, button);
        self.site_at = Some(OpenSite::one_button(pos, raise_key(turn, id)));
    }

    /// 按下清单页的开工按钮；不是这种按钮返回 `None`，否则返回要提示玩家的话（联机时没有）。
    pub(super) fn press_raise(
        &mut self,
        game: &mut VoxelGame,
        pos: BlockPos,
        key: &str,
    ) -> Option<Option<String>> {
        let (turn, id) = parse_raise(key)?;
        // 联机由服务端核对权限和材料，结果从公告里来。
        if game.request_hall(pos, id, turn) {
            return Some(None);
        }
        let depot = match self.creative() {
            true => None,
            false => match game.find_depot([pos.x, pos.y, pos.z]) {
                Some(depot) => Some(depot),
                None => return Some(Some(tr("desk.vui.print.no_depot"))),
            },
        };
        let (text, n) = match game.hall_raise(pos, id, turn, depot) {
            Ok(n) => ("desk.vui.structure.building", n),
            Err(n) => ("desk.vui.print.blocked", n),
        };
        Some(Some(tr_args(text, &[("n", &n.to_string())])))
    }

    fn creative(&mut self) -> bool {
        self.ui.with_survival(|s| s.mode) == mw_play::Mode::Creative
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_button_remembers_the_print_and_its_turn() {
        assert_eq!(
            parse_raise(&raise_key(3, "works_hall")),
            Some((3, "works_hall"))
        );
        assert_eq!(parse_raise("megabuild"), None);
    }
}
