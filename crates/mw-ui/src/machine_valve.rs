//! 机器窗口里的进汽阀按钮（大型汽轮机）：在 0% 到 150% 的七档之间循环切换。
//!
//! 界面只管显示与点击，不知道阀门从哪来：设备在 [`crate::machine::MachineModel::valve`] 里给出设定，
//! 点击后界面调用 [`crate::machine::MachineModel::set_valve`]，由设备去落实。百分比以叶轮默认进汽量为 100%。

use crate::draw::DrawList;
use crate::widgets::{button, tooltip_lines};

/// 进汽阀的当前设定（毫升/秒）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ValveSetting {
    /// 现在有效的进汽量。
    pub now: u64,
    /// 叶轮的默认进汽量，按钮上的 100%。
    pub default: u64,
    /// 叶轮允许的最大进汽量。
    pub max: u64,
}

/// 把 0 到最大值六等分，共七档。
const STEPS: u64 = 6;

impl ValveSetting {
    /// 当前所在的档，0 至 6，取最近的一档。
    fn step(&self) -> u64 {
        if self.max == 0 {
            return 0;
        }
        ((self.now.min(self.max) * STEPS * 2 + self.max) / (self.max * 2)).min(STEPS)
    }

    /// 点击后的进汽量：往大一档，满档回到 0；`back` 反向。
    pub fn next(&self, back: bool) -> u64 {
        let n = STEPS + 1;
        let to = (self.step() + if back { n - 1 } else { 1 }) % n;
        self.max * to / STEPS
    }

    /// 相对默认进汽量的百分比。
    pub fn percent(&self) -> u64 {
        self.now * 100 / self.default.max(1)
    }
}

/// 点击：指针在按钮上就让设备换进汽量并返回 `true`，右键倒退。
pub(crate) fn click(
    machine: &mut dyn crate::machine::MachineModel,
    origin: (f32, f32),
    pointer: (f32, f32),
    back: bool,
) -> bool {
    let Some(valve) = machine.valve() else {
        return false;
    };
    let hit = crate::machine_recipe::button_rect(origin).contains(pointer.0, pointer.1);
    if hit {
        machine.set_valve(valve.next(back));
    }
    hit
}

/// 画按钮；指针在上面时给出悬停说明。
pub(crate) fn draw(
    out: &mut DrawList,
    origin: (f32, f32),
    valve: ValveSetting,
    pointer: (f32, f32),
    screen: (f32, f32),
) {
    let rect = crate::machine_recipe::button_rect(origin);
    let hover = rect.contains(pointer.0, pointer.1);
    let label = crate::i18n::tr_args("ui.machine.valve", &[("pct", &valve.percent().to_string())]);
    button(out, rect, &label, hover, true);
    if hover {
        let hint = crate::i18n::tr("ui.machine.valve_hint");
        let tip = crate::i18n::tr_args(
            "ui.machine.valve_tip",
            &[
                ("now", &valve.now.to_string()),
                ("max", &valve.max.to_string()),
            ],
        );
        tooltip_lines(out, &[&hint, &tip], pointer.0, pointer.1, screen);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valve(now: u64) -> ValveSetting {
        ValveSetting {
            now,
            default: 200,
            max: 300,
        }
    }

    #[test]
    fn clicking_steps_through_seven_levels_and_wraps() {
        // 上限 300，每档 50：0、50、100、150、200（默认，100%）、250、300（150%）。
        let mut now = 0;
        let mut seen = Vec::new();
        for _ in 0..8 {
            now = valve(now).next(false);
            seen.push(now);
        }
        assert_eq!(seen, [50, 100, 150, 200, 250, 300, 0, 50]);
        assert_eq!(valve(0).next(true), 300);
        assert_eq!(valve(200).percent(), 100);
        assert_eq!(valve(300).percent(), 150);
    }

    #[test]
    fn an_off_grid_value_snaps_to_the_nearest_level_first() {
        assert_eq!(valve(120).next(false), 150);
        assert_eq!(valve(120).next(true), 50);
        assert_eq!(valve(999).next(false), 0, "超过上限按满档算");
    }
}
