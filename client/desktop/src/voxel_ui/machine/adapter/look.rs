//! 联机与只读窗口的状态色、读数行和版面。

use super::readout_only;
use mw_play::{MachineWindow, WindowState};
use mw_ui::i18n::tr_args;
use mw_ui::machine::{GaugeKind, GaugeSpec, MachineSpec, Tone, ROW_HEIGHT};
use mw_ui::Rect;

pub(super) fn tone(win: &MachineWindow) -> Tone {
    match (win.state, win.reason) {
        _ if win.pumped.as_ref().is_some_and(|p| !p.formed) => Tone::Blocked,
        _ if win.generator.is_some() || readout_only(win) => Tone::Quiet,
        (WindowState::Running, _) => Tone::Running,
        (WindowState::Paused, _) | (WindowState::Idle, 2 | 4 | 5 | 7 | 17..=19) => Tone::Blocked,
        (WindowState::Idle, 6 | 20 | 22) => Tone::Quiet,
        (WindowState::Idle, _) => Tone::Waiting,
    }
}

/// 只读窗口的版面：逐行文字，蓄能站成形后下面再加一条电量条。
pub(super) fn readout_layout(
    name: &str,
    lines: &[String],
    win: &MachineWindow,
) -> (MachineSpec, [(u64, u64); 2]) {
    let text = 24.0_f32.max(lines.len() as f32 * ROW_HEIGHT);
    let mut spec = MachineSpec {
        title: name.to_owned(),
        height: text,
        slots: Vec::new(),
        gauges: Vec::new(),
    };
    let mut gauges = [(0, 1); 2];
    if let Some(p) = win.pumped.as_ref().filter(|p| p.formed) {
        spec.height = text + 34.0;
        spec.gauges.push(GaugeSpec {
            rect: Rect::new(0.0, text + 4.0, 348.0, 12.0),
            kind: GaugeKind::Progress,
            label: mw_ui::i18n::tr("ui.machine.store_gauge"),
        });
        gauges[0] = (p.stored_units, p.max_units.max(1));
    }
    (spec, gauges)
}

pub(super) fn readout(duration_ms: u64) -> String {
    if duration_ms == 0 {
        return mw_ui::i18n::tr("ui.machine.readout_idle");
    }
    let secs = format!("{:.1}", duration_ms as f64 / 1000.0);
    tr_args("ui.machine.readout_time", &[("secs", &secs)])
}
