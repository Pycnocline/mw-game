//! 机器的配方按钮和配方列表：按钮显示当前选择，点开后按行列出每条配方的用料和产物。
//!
//! 界面只管显示与点击，不知道配方从哪来：设备在 [`crate::machine::MachineModel::recipes`] 里给出选项，
//! 点击后界面调用 [`crate::machine::MachineModel::choose_recipe`]，由设备去落实。

use mw_items::{ItemId, ItemRegistry};

use crate::draw::{Align, Color, DrawList, Rect};
use crate::theme::*;
use crate::widgets::{button, count_label, panel, tooltip_lines};

/// 一个可选配方。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecipeOption {
    /// 配方编号，原样交回 `choose_recipe`。
    pub id: u32,
    /// 按钮上的短名，通常是主产物的名字。
    pub label: String,
    /// 悬停时的完整说明，例如“铁锭 ×2 → 齿轮 ×1”。
    pub tip: String,
    /// 一批的用料。
    pub inputs: Vec<(ItemId, u32)>,
    /// 一批的产物。
    pub outputs: Vec<(ItemId, u32)>,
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
    fn current_option(&self) -> Option<&RecipeOption> {
        self.current
            .and_then(|id| self.options.iter().find(|o| o.id == id))
    }
}

/// 按钮在机器区里的位置，`origin` 是机器区左上角。
pub(crate) fn button_rect(origin: (f32, f32)) -> Rect {
    Rect::new(origin.0 + 130.0, origin.1 + 58.0, 92.0, 22.0)
}

/// 点击机器区里的按钮：是配方按钮就返回 `true`（打开列表），阀门按钮直接处理。
pub(crate) fn click(
    machine: &mut dyn crate::machine::MachineModel,
    origin: (f32, f32),
    pointer: (f32, f32),
    back: bool,
    picker: &mut Option<usize>,
) -> bool {
    if machine.recipes().is_none() {
        return crate::machine_valve::click(machine, origin, pointer, back);
    }
    let hit = button_rect(origin).contains(pointer.0, pointer.1);
    if hit {
        *picker = Some(0);
    }
    hit
}

const ROW: f32 = 40.0;

/// 列表盖住整个窗口，一页能放几行。
fn per_page(window: Rect) -> usize {
    (((window.h - 34.0 - 30.0) / ROW) as usize).max(1)
}

fn row_rect(window: Rect, i: usize) -> Rect {
    Rect::new(
        window.x + PAD,
        window.y + 28.0 + i as f32 * ROW,
        window.w - 2.0 * PAD,
        ROW - 3.0,
    )
}

/// 翻页，停在首末页。
pub(crate) fn scroll(pick: &RecipePick, window: Rect, page: usize, delta: i32) -> usize {
    // 第一行固定是“自动”。
    let last = pick.options.len() / per_page(window);
    let to = page as i64 + i64::from(delta.signum());
    to.clamp(0, last as i64) as usize
}

/// 指针下这一行对应的选择：第 0 行是“自动”。
pub(crate) fn row_at(
    pick: &RecipePick,
    window: Rect,
    page: usize,
    pointer: (f32, f32),
) -> Option<Option<u32>> {
    let per = per_page(window);
    let first = page * per;
    (0..per)
        .filter(|i| first + i <= pick.options.len())
        .find(|&i| row_rect(window, i).contains(pointer.0, pointer.1))
        .map(|i| (first + i).checked_sub(1).map(|n| pick.options[n].id))
}

/// 一行里从右往左排：产物、箭头、用料。
fn draw_io(out: &mut DrawList, reg: &ItemRegistry, row: Rect, option: &RecipeOption) {
    let mut x = row.right() - 4.0;
    let icon = |out: &mut DrawList, x: &mut f32, (item, n): (ItemId, u32)| {
        *x -= 30.0;
        let r = Rect::new(*x, row.y + (row.h - 28.0) / 2.0, 28.0, 28.0);
        out.item(r, item, Color::rgb(reg.get(item).color));
        count_label(out, r, n);
    };
    for &o in option.outputs.iter().rev() {
        icon(out, &mut x, o);
    }
    x -= 20.0;
    out.text(x + 4.0, row.y + 12.0, "→", TEXT_SIZE, TEXT_DIM, Align::Left);
    for &i in option.inputs.iter().rev() {
        icon(out, &mut x, i);
    }
}

pub(crate) fn draw_picker(
    out: &mut DrawList,
    reg: &ItemRegistry,
    window: Rect,
    pick: &RecipePick,
    page: usize,
    pointer: (f32, f32),
) {
    panel(out, window, &crate::i18n::tr("ui.machine.recipe_list"));
    let per = per_page(window);
    let first = page * per;
    for i in 0..per {
        let Some(n) = (first + i <= pick.options.len()).then(|| (first + i).checked_sub(1)) else {
            break;
        };
        let option = n.map(|n| &pick.options[n]);
        let row = row_rect(window, i);
        let chosen = option.map(|o| o.id) == pick.current;
        button(out, row, "", row.contains(pointer.0, pointer.1), true);
        if chosen {
            out.fill(Rect::new(row.x, row.y, 5.0, row.h), ACCENT);
        }
        let label = option.map_or_else(
            || crate::i18n::tr("ui.machine.recipe_auto_tip"),
            |o| o.label.clone(),
        );
        let at = (row.x + 12.0, row.y + (row.h - TEXT_SIZE) / 2.0);
        out.text(at.0, at.1, label, TEXT_SIZE, TEXT, Align::Left);
        if let Some(o) = option {
            draw_io(out, reg, row, o);
        }
    }
    let pages = pick.options.len() / per + 1;
    let foot = format!(
        "{}/{pages}  {}",
        page + 1,
        crate::i18n::tr("ui.machine.recipe_close")
    );
    out.text(
        window.x + window.w / 2.0,
        window.bottom() - 20.0,
        foot,
        TEXT_SIZE,
        TEXT_DIM,
        Align::Center,
    );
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
