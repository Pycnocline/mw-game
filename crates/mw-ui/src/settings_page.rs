//! 设置页：分成画面、操作、声音、界面、开发者几页，每页两列控件。
//! 标题和页签固定在顶部，“完成”固定在底部；窗口太矮放不下时中间区域按行滚动并显示滚动条。

use crate::draw::Rect;
use crate::input::{Button, UiEvent};
use crate::scale::SETTINGS_WIDTH;
use crate::settings::{Field, Settings, FIELDS};
use crate::theme::*;

/// 页签：名称和这一页的控件。
pub const TABS: [(&str, &[Cell]); 5] = [
    (
        "settings.tab.graphics",
        &[
            Cell::Field(Field::RenderDistance),
            Cell::Field(Field::DetailDistance),
            Cell::Field(Field::Fov),
            Cell::Field(Field::Vsync),
            Cell::Field(Field::FpsCap),
            Cell::Field(Field::ShowFps),
        ],
    ),
    (
        "settings.tab.controls",
        &[Cell::Field(Field::Sensitivity), Cell::Keys],
    ),
    ("settings.tab.audio", &[Cell::Field(Field::Volume)]),
    (
        "settings.tab.interface",
        &[
            Cell::Field(Field::GuiScale),
            Cell::Field(Field::LookPanel),
            Cell::Field(Field::AdvancedTips),
            Cell::Field(Field::Language),
        ],
    ),
    ("settings.tab.dev", &[Cell::Field(Field::DevProbe)]),
];

/// 一页里的一个控件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cell {
    /// 滑条或开关。
    Field(Field),
    /// 打开按键设置。
    Keys,
}

const CELL_H: f32 = 34.0;
const GAP: f32 = 12.0;
const HEAD_H: f32 = 30.0;
const TABS_H: f32 = 26.0;
const FOOT_H: f32 = 34.0;
const BAR_W: f32 = 6.0;
/// 单列和双列的分界：每列至少这么宽才排两列。
const MIN_COL: f32 = 200.0;

/// 一次输入的结果，由菜单转成动作。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// 没有需要上报的变化。
    None,
    /// 设置变了。
    Changed,
    /// 点了“完成”或按了 Esc。
    Done,
    /// 点了“按键设置…”。
    OpenKeys,
}

/// 设置页的状态：当前页签、滚动行数、正在拖的控件。
#[derive(Debug, Default)]
pub struct SettingsPage {
    tab: usize,
    scroll: usize,
    dragging: Option<Field>,
    bar_drag: bool,
}

/// 当前窗口大小下的几何。
struct Geometry {
    panel: Rect,
    tabs: Vec<Rect>,
    viewport: Rect,
    cols: usize,
    cell_w: f32,
    visible_rows: usize,
    done: Rect,
}

fn geometry(size: (f32, f32), rows_needed: usize) -> Geometry {
    let width = SETTINGS_WIDTH.min((size.0 - 8.0).max(120.0));
    let inner = width - 2.0 * PAD - BAR_W - 4.0;
    let cols = if inner >= 2.0 * MIN_COL + GAP { 2 } else { 1 };
    let cell_w = (inner - GAP * (cols as f32 - 1.0)) / cols as f32;
    let fixed = HEAD_H + TABS_H + 6.0 + FOOT_H + PAD;
    let fit = (((size.1 - 8.0 - fixed) / CELL_H).floor() as usize).max(1);
    let visible_rows = fit.min(rows_needed.max(1));
    let h = fixed + visible_rows as f32 * CELL_H;
    let panel = Rect::new(
        ((size.0 - width) / 2.0).floor(),
        ((size.1 - h) / 2.0).floor().max(0.0),
        width,
        h,
    );
    let tab_w = (width - 2.0 * PAD) / TABS.len() as f32;
    let tabs = (0..TABS.len())
        .map(|i| {
            Rect::new(
                panel.x + PAD + i as f32 * tab_w,
                panel.y + HEAD_H,
                tab_w - 4.0,
                TABS_H,
            )
        })
        .collect();
    let viewport = Rect::new(
        panel.x + PAD,
        panel.y + HEAD_H + TABS_H + 6.0,
        inner,
        visible_rows as f32 * CELL_H,
    );
    let done = Rect::new(
        panel.x + PAD,
        panel.bottom() - FOOT_H - PAD / 2.0,
        width - 2.0 * PAD,
        FOOT_H - 4.0,
    );
    Geometry {
        panel,
        tabs,
        viewport,
        cols,
        cell_w,
        visible_rows,
        done,
    }
}

/// 一页最多需要几行（取各页最大值，所以换页时面板高度不跳）。
fn max_rows(cols: usize) -> usize {
    TABS.iter()
        .map(|t| t.1.len().div_ceil(cols))
        .max()
        .unwrap_or(1)
}

fn label(f: Field) -> String {
    FIELDS
        .iter()
        .find(|x| x.0 == f)
        .map_or_else(String::new, |x| crate::i18n::tr(x.1))
}

impl SettingsPage {
    fn geo(&self, size: (f32, f32)) -> Geometry {
        let cols = if (SETTINGS_WIDTH.min((size.0 - 8.0).max(120.0)) - 2.0 * PAD - BAR_W - 4.0)
            >= 2.0 * MIN_COL + GAP
        {
            2
        } else {
            1
        };
        geometry(size, max_rows(cols))
    }

    fn cells(&self) -> &'static [Cell] {
        TABS[self.tab].1
    }

    fn total_rows(&self, g: &Geometry) -> usize {
        self.cells().len().div_ceil(g.cols)
    }

    fn max_scroll(&self, g: &Geometry) -> usize {
        self.total_rows(g).saturating_sub(g.visible_rows)
    }

    /// 控件在视口里的矩形；滚出视口返回 `None`。
    fn cell_rect(&self, g: &Geometry, i: usize) -> Option<Rect> {
        let (row, col) = (i / g.cols, i % g.cols);
        let r = row
            .checked_sub(self.scroll)
            .filter(|r| *r < g.visible_rows)?;
        Some(Rect::new(
            g.viewport.x + col as f32 * (g.cell_w + GAP),
            g.viewport.y + r as f32 * CELL_H,
            g.cell_w,
            CELL_H - 4.0,
        ))
    }

    fn slider(cell: Rect) -> Rect {
        Rect::new(cell.x, cell.y + 20.0, cell.w, 8.0)
    }

    /// 滚动条轨道；不需要滚动时没有。
    fn track(&self, g: &Geometry) -> Option<Rect> {
        (self.max_scroll(g) > 0)
            .then(|| Rect::new(g.viewport.right() + 4.0, g.viewport.y, BAR_W, g.viewport.h))
    }

    fn drag_to(&mut self, g: &Geometry, y: f32, track: Rect) {
        let max = self.max_scroll(g);
        let t = ((y - track.y) / track.h).clamp(0.0, 1.0);
        self.scroll = (t * max as f32).round() as usize;
    }

    fn apply_slider(&self, g: &Geometry, f: Field, x: f32, s: &mut Settings) {
        let i = self.cells().iter().position(|c| *c == Cell::Field(f));
        if let Some(r) = i.and_then(|i| self.cell_rect(g, i)) {
            let bar = Self::slider(r);
            s.set_fraction(f, (x - bar.x) / bar.w);
        }
    }

    /// 处理一次输入。`pointer` 是最近的鼠标位置。
    pub fn event(
        &mut self,
        size: (f32, f32),
        pointer: (f32, f32),
        ev: &UiEvent,
        s: &mut Settings,
    ) -> Outcome {
        let g = self.geo(size);
        match *ev {
            UiEvent::Move { x, y } => {
                if self.bar_drag {
                    if let Some(t) = self.track(&g) {
                        self.drag_to(&g, y, t);
                    }
                } else if let Some(f) = self.dragging {
                    self.apply_slider(&g, f, x, s);
                    return Outcome::Changed;
                }
                Outcome::None
            }
            UiEvent::Release { .. } => {
                self.dragging = None;
                self.bar_drag = false;
                Outcome::None
            }
            UiEvent::Scroll(d) => {
                let max = self.max_scroll(&g) as i32;
                self.scroll = (self.scroll as i32 + d.signum()).clamp(0, max) as usize;
                Outcome::None
            }
            UiEvent::Press {
                button: Button::Left,
                ..
            } => self.press(&g, pointer, s),
            _ => Outcome::None,
        }
    }

    fn press(&mut self, g: &Geometry, at: (f32, f32), s: &mut Settings) -> Outcome {
        if g.done.contains(at.0, at.1) {
            return Outcome::Done;
        }
        if let Some(i) = g.tabs.iter().position(|r| r.contains(at.0, at.1)) {
            self.tab = i;
            self.scroll = 0;
            return Outcome::None;
        }
        if let Some(t) = self
            .track(g)
            .filter(|t| Rect::new(t.x - 4.0, t.y, t.w + 8.0, t.h).contains(at.0, at.1))
        {
            self.bar_drag = true;
            self.drag_to(g, at.1, t);
            return Outcome::None;
        }
        let hit = (0..self.cells().len())
            .find(|&i| self.cell_rect(g, i).is_some_and(|r| r.contains(at.0, at.1)));
        match hit.map(|i| self.cells()[i]) {
            Some(Cell::Keys) => Outcome::OpenKeys,
            Some(Cell::Field(f)) if Settings::is_toggle(f) => {
                s.toggle(f);
                if f == Field::Language {
                    crate::i18n::sync_locale(&s.locale);
                }
                Outcome::Changed
            }
            Some(Cell::Field(f)) => {
                self.dragging = Some(f);
                self.apply_slider(g, f, at.0, s);
                Outcome::Changed
            }
            None => Outcome::None,
        }
    }
}

mod draw;
