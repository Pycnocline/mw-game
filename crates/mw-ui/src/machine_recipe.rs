//! 机器窗口里的配方按钮，以及标题栏的状态文字：在“自动”和机器能做的配方之间循环切换。
//!
//! 界面只管显示与点击，不知道配方从哪来：设备在 [`crate::machine::MachineModel::recipes`] 里给出选项，
//! 点击后界面调用 [`crate::machine::MachineModel::choose_recipe`]，由设备去落实。

use crate::draw::{Align, DrawList, Rect};
use crate::theme::{PAD, TEXT_DIM, TEXT_SIZE};
use crate::widgets::{button, tooltip_lines};

/// 一个可选配方。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecipeOption {
    /// 配方编号，原样交回 `choose_recipe`。
    pub id: u32,
    /// 按钮上的短名，通常是主产物的名字。
    pub label: String,
    /// 悬停时的完整说明，例如“铁锭 ×2 → 齿轮 ×1”。
    pub tip: String,
}

/// 窗口的配方选项与当前选择。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecipePick {
    /// 机器能做的全部配方，按配方表顺序。
    pub options: Vec<RecipeOption>,
    /// 当前指定的配方，`None` 为按库存自动选。
    pub current: Option<u32>,
}

impl RecipePick {
    /// 点击后的选择：自动 → 第一条 → … → 最后一条 → 自动；`back` 反向走。
    pub fn next(&self, back: bool) -> Option<u32> {
        let n = self.options.len();
        let at = self
            .current
            .and_then(|id| self.options.iter().position(|o| o.id == id));
        // 位置 0 是“自动”，位置 i + 1 是第 i 条配方。
        let now = at.map_or(0, |i| i + 1);
        let to = if back {
            (now + n) % (n + 1)
        } else {
            (now + 1) % (n + 1)
        };
        to.checked_sub(1).map(|i| self.options[i].id)
    }

    fn current_option(&self) -> Option<&RecipeOption> {
        self.current
            .and_then(|id| self.options.iter().find(|o| o.id == id))
    }
}

/// 按钮在机器区里的位置，`origin` 是机器区左上角。
pub(crate) fn button_rect(origin: (f32, f32)) -> Rect {
    Rect::new(origin.0 + 130.0, origin.1 + 58.0, 92.0, 22.0)
}

/// 标题栏右侧的状态文字；没有就不画。
pub(crate) fn status_note(out: &mut DrawList, panel: Rect, text: Option<String>) {
    if let Some(text) = text {
        let at = (panel.right() - PAD, panel.y + 8.0);
        out.text(at.0, at.1, text, TEXT_SIZE, TEXT_DIM, Align::Right);
    }
}

/// 点击：指针在按钮上就让设备换配方并返回 `true`，右键倒退。
pub(crate) fn click(
    machine: &mut dyn crate::machine::MachineModel,
    origin: (f32, f32),
    pointer: (f32, f32),
    back: bool,
) -> bool {
    let Some(pick) = machine.recipes() else {
        return crate::machine_valve::click(machine, origin, pointer, back);
    };
    let hit = button_rect(origin).contains(pointer.0, pointer.1);
    if hit {
        machine.choose_recipe(pick.next(back));
    }
    hit
}

/// 画配方按钮或阀门按钮（同一个位置，一台机器只有其一）。
pub(crate) fn draw_controls(
    out: &mut DrawList,
    origin: (f32, f32),
    machine: &dyn crate::machine::MachineModel,
    pointer: (f32, f32),
    screen: (f32, f32),
) {
    if let Some(pick) = machine.recipes() {
        draw(out, origin, &pick, pointer, screen);
    } else if let Some(valve) = machine.valve() {
        crate::machine_valve::draw(out, origin, valve, pointer, screen);
    }
}

/// 画按钮；指针在上面时给出悬停说明。
fn draw(
    out: &mut DrawList,
    origin: (f32, f32),
    pick: &RecipePick,
    pointer: (f32, f32),
    screen: (f32, f32),
) {
    let rect = button_rect(origin);
    let hover = rect.contains(pointer.0, pointer.1);
    let cur = pick.current_option();
    let label = cur.map_or_else(
        || crate::i18n::tr("ui.machine.recipe_auto"),
        |o| o.label.clone(),
    );
    button(out, rect, &label, hover, true);
    if hover {
        let hint = crate::i18n::tr("ui.machine.recipe_hint");
        let tip = cur.map_or_else(
            || crate::i18n::tr("ui.machine.recipe_auto_tip"),
            |o| o.tip.clone(),
        );
        tooltip_lines(out, &[&hint, &tip], pointer.0, pointer.1, screen);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pick(current: Option<u32>) -> RecipePick {
        let opt = |id: u32| RecipeOption {
            id,
            label: format!("r{id}"),
            tip: String::new(),
        };
        RecipePick {
            options: vec![opt(7), opt(9), opt(11)],
            current,
        }
    }

    #[test]
    fn clicking_cycles_through_auto_and_every_recipe_in_both_directions() {
        let mut c = None;
        let mut seen = Vec::new();
        for _ in 0..4 {
            c = pick(c).next(false);
            seen.push(c);
        }
        assert_eq!(seen, [Some(7), Some(9), Some(11), None]);
        assert_eq!(pick(None).next(true), Some(11));
        assert_eq!(pick(Some(7)).next(true), None);
        assert_eq!(
            pick(Some(99)).next(false),
            Some(7),
            "不认识的当前值按自动算"
        );
    }
}
