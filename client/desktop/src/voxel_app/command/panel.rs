//! 指挥视角的屏幕提示：按键说明、已标块数和当前框的尺寸。

use super::{Command, Play};
use mw_command::Area;

impl Play {
    /// 画面下方的操作提示和正在框选的尺寸。
    pub(in crate::voxel_app) fn command_panel(
        command: &Command,
        cut: Option<i32>,
        keeps: bool,
        ctx: &egui::Context,
    ) {
        let Some(v) = &command.view else { return };
        let size = match (v.drag, v.hover) {
            (Some(a), Some(b)) => Some(Area::drag([a[0], a[2]], [b[0], b[2]]).size()),
            _ => command.marks.areas().last().map(Area::size),
        };
        egui::Area::new(egui::Id::new("command_panel"))
            .anchor(egui::Align2::CENTER_BOTTOM, [0., -96.])
            .interactable(false)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.label(mw_ui::i18n::tr("desk.command.keys"));
                    let count = command.marks.areas().len().to_string();
                    let text = match size {
                        Some([w, d]) => mw_ui::i18n::tr_args(
                            "desk.command.sized",
                            &[
                                ("count", &count),
                                ("width", &w.to_string()),
                                ("depth", &d.to_string()),
                            ],
                        ),
                        None => mw_ui::i18n::tr_args("desk.command.marks", &[("count", &count)]),
                    };
                    ui.label(text);
                    let layers = command.layers().to_string();
                    ui.label(mw_ui::i18n::tr_args(
                        "desk.command.layers",
                        &[("layers", &layers)],
                    ));
                    ui.label(mw_ui::i18n::tr(if keeps {
                        "desk.command.keep_on"
                    } else {
                        "desk.command.keep_off"
                    }));
                    if let Some(top) = cut {
                        ui.label(mw_ui::i18n::tr_args(
                            "desk.command.cut",
                            &[("y", &top.to_string())],
                        ));
                    }
                });
            });
    }
}
