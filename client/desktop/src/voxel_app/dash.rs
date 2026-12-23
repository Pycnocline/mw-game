//! 坐在载具上时屏幕下方的几行字：起飞提示、速度和高度、这辆的按键。
use super::Play;
use mw_play::{Craft, DashHint, Gauge};
use mw_ui::i18n::{tr, tr_args};
use mw_ui::Action;

/// 电动机电不够时的一行。
fn power_line(gauge: Gauge) -> Option<String> {
    Some(match gauge.power? {
        0 => tr("desk.dash.no_power").to_owned(),
        share => tr_args("desk.dash.low_power", &[("share", &share.to_string())]),
    })
}

/// 对接上了的一行：在装货、卸货还是通着电。
fn dock_line(gauge: Gauge) -> Option<String> {
    let parts = [
        (gauge.loads, "desk.dash.dock_loads"),
        (gauge.unloads, "desk.dash.dock_unloads"),
        (gauge.plugged, "desk.dash.dock_power"),
    ];
    let lit: Vec<_> = parts.iter().filter(|p| p.0).map(|p| tr(p.1)).collect();
    let what = lit.join(" · ");
    (!lit.is_empty()).then(|| tr_args("desk.dash.docked", &[("what", &what)]))
}

impl Play {
    /// 没坐在载具上时是空的。
    pub(super) fn dash_lines(&self) -> Vec<String> {
        let Some(dash) = self.game.vehicle_dash() else {
            return Vec::new();
        };
        let settings = &self.vui.ui.ui.settings;
        let mode = self.pad.prompt_mode();
        let key = |a| mode.action_label(a, &settings.keys, &settings.pad_binds);
        let mut lines = Vec::new();
        if let Some(hint) = dash.hint {
            let up = key(Action::Jump);
            lines.push(match hint {
                DashHint::PullUp => tr_args("desk.dash.pull_up", &[("key", &up)]),
                DashHint::Faster(need) => tr_args(
                    "desk.dash.faster",
                    &[
                        ("key", &key(Action::Forward)),
                        ("speed", &format!("{need:.0}")),
                    ],
                ),
            });
        }
        lines.extend(power_line(dash.gauge));
        lines.extend(dock_line(dash.gauge));
        let speed = format!("{:.0}", dash.speed);
        lines.push(match dash.height {
            Some(h) => tr_args(
                "desk.dash.speed_height",
                &[("speed", &speed), ("height", &format!("{h:.0}"))],
            ),
            None => tr_args("desk.dash.speed", &[("speed", &speed)]),
        });
        // 用触屏时按钮就在屏幕上，不提示键盘按键。
        if !self.touch.seen() {
            let (up, down) = match dash.craft {
                Craft::Car | Craft::Boat => ("desk.dash.brake", None),
                Craft::Lifter => ("desk.dash.up", Some("desk.dash.down")),
                Craft::Plane => ("desk.dash.nose_up", Some("desk.dash.nose_down")),
            };
            let pair = |a, b| format!("{} {}", key(a), key(b));
            let mut parts = vec![
                format!(
                    "{} {}",
                    pair(Action::Forward, Action::Back),
                    tr("desk.dash.go")
                ),
                format!(
                    "{} {}",
                    pair(Action::Left, Action::Right),
                    tr("desk.dash.turn")
                ),
                format!("{} {}", key(Action::Jump), tr(up)),
            ];
            if let Some(down) = down {
                parts.push(format!("{} {}", key(Action::Sprint), tr(down)));
            }
            parts.push(format!("{} {}", key(Action::Sneak), tr("desk.dash.leave")));
            lines.push(parts.join(" · "));
        }
        lines
    }
}
