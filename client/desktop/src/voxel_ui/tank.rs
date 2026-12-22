//! 储罐页：右键储罐方块，列出整根连柱每个罐的液体与存量。
//!
//! 页面只读。单机读本机连柱，联机由服务端回同一份 `TankWindow`（与机器窗口同一条查询），
//! 两边都走 [`VoxelUi::show_tank`]，文字一致。

use super::VoxelUi;
use mw_play::{fluid_label, TankWindow, VoxelGame};
use mw_ui::draw::Color;
use mw_ui::i18n::{tr, tr_args};
use mw_ui::{TankRow, UiAction};
use mw_world::BlockPos;

/// 液体在液量条上的颜色；没单独定的用青色。
fn fluid_color(key: &str) -> Color {
    Color::rgb(match key {
        "water" => 0x2f6fd0,
        "crude_oil" => 0x4a3b33,
        "light_oil" | "naphtha" => 0xc99a3a,
        "light_gas" | "hydrogen" => 0xb9c4d6,
        "oxygen" => 0x8fd3e8,
        k if k.starts_with("enriched_fuel") => 0x7bbf3a,
        _ => 0x3aa89a,
    })
}

impl VoxelUi {
    /// 单机右键储罐：读本机连柱并开页。那里没有工厂线时什么也不开。
    pub(super) fn open_tank(&mut self, game: &VoxelGame, pos: BlockPos) {
        if let Some(win) = game.tank_window_at(pos) {
            self.lock.open(pos, true, None);
            self.show_tank(&win, true);
        } else {
            // 同一个右键目标通道也承载站点页。
            self.open_site(game, pos);
        }
    }

    /// 摆出储罐页：最上面的罐在最上，玩家看着的那一格描边。
    pub(super) fn show_tank(&mut self, win: &TankWindow, open: bool) {
        let ml = |n: u32| n.to_string();
        let rows = win
            .cells
            .iter()
            .enumerate()
            .rev()
            .map(|(i, c)| {
                let cap = ml(c.capacity);
                let label = match &c.fluid {
                    Some(key) => tr_args(
                        "ui.tank.row_fluid",
                        &[
                            ("name", &fluid_label(key)),
                            ("amount", &ml(c.amount)),
                            ("cap", &cap),
                        ],
                    ),
                    None => tr_args("ui.tank.row_empty", &[("cap", &cap)]),
                };
                TankRow {
                    label,
                    fill: if c.capacity == 0 {
                        0.0
                    } else {
                        c.amount as f32 / c.capacity as f32
                    },
                    marked: i == usize::from(win.at),
                    color: fluid_color(c.fluid.as_deref().unwrap_or("")),
                }
            })
            .collect();
        let total = tr_args(
            "ui.tank.total",
            &[
                ("amount", &win.total().to_string()),
                ("cap", &win.capacity().to_string()),
            ],
        );
        self.ui.ui.open_tank(tr("ui.tank.title"), rows, total);
        if open {
            self.ui.notify(UiAction::Opened);
        }
    }
}
