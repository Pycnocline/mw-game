//! 砂床窗口：一张能用鼠标挖槽的格子图，加铸模、锡量和开炉按钮。
//!
//! 只认格子和文字，不认识浇铸规则：外壳给出 [`CastingView`]，窗口回报 [`CastingCmd`]，
//! 外壳执行后再给新的一份。铜水流动按外壳给的先后次序和已过时间画。

use crate::action::UiAction;
use crate::draw::{Align, Color, DrawList, Rect};
use crate::i18n::tr;
use crate::input::{Button, Key, UiEvent};
use crate::theme::*;
use crate::widgets::{button, panel};

/// 砂床上一格的样子。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CastCell {
    Sand,
    /// 挖开的槽，也用于浇口。
    Channel,
    /// 铸模。
    Mold,
}

/// 窗口要显示的全部内容。
#[derive(Debug, Clone, PartialEq)]
pub struct CastingView {
    /// 宽几格。
    pub width: u8,
    /// 按行排的格子。
    pub cells: Vec<CastCell>,
    /// 各套铸模的名字。
    pub tabs: Vec<String>,
    /// 选中的铸模。
    pub tab: usize,
    /// 锡量一行。
    pub tin: String,
    /// 下方的说明，每项一行。
    pub lines: Vec<String>,
    /// 最后一行是坏消息，用警示色。
    pub warn: bool,
    /// 会不会照手艺簿摆。
    pub learned: bool,
    /// 能不能开炉。
    pub ready: bool,
    /// 铜水流过的格：（按行数的序号，离浇口几步）。没开炉时为空。
    pub flow: Vec<(u16, u32)>,
}

/// 玩家在窗口里做的一件事。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CastingCmd {
    /// 挖开（真）或填回一格。
    Dig((u8, u8), bool),
    /// 换第几套铸模。
    Tab(usize),
    /// 锡加一份（真）或减一份。
    Tin(bool),
    Smooth,
    Recall,
    Pour,
}

/// 铜水每秒流几格。
pub const FLOW_SPEED: f32 = 13.0;
/// 流完后多少格的时间算冷透。
const COOL_TAIL: f32 = 26.0;

const SAND: [Color; 2] = [Color::rgb(0xa67c4e), Color::rgb(0x9c7346)];
const MOLD: Color = Color::rgb(0x5d3f26);
const CHANNEL: Color = Color::rgb(0x3d2817);
/// 铜水从最烫到冷透。
const METAL: [Color; 4] = [
    Color::rgb(0xfff2c0),
    Color::rgb(0xffb034),
    Color::rgb(0xdd5a1c),
    Color::rgb(0xcf9150),
];

/// 流动总共要播多少秒。
pub fn flow_seconds(flow: &[(u16, u32)]) -> f32 {
    let far = flow.iter().map(|f| f.1).max().unwrap_or(0);
    (far as f32 + COOL_TAIL) / FLOW_SPEED
}

fn mix(a: Color, b: Color, t: f32) -> Color {
    let m = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * t) as u8;
    Color(m(a.0, b.0), m(a.1, b.1), m(a.2, b.2), 255)
}

/// 到达后又过了 `age` 格时间的铜水颜色。
fn metal(age: f32) -> Color {
    let t = (age / COOL_TAIL).clamp(0.0, 1.0) * (METAL.len() - 1) as f32;
    let i = (t as usize).min(METAL.len() - 2);
    mix(METAL[i], METAL[i + 1], t - i as f32)
}

pub struct CastingScreen {
    size: (f32, f32),
    rect: Rect,
    /// 一格的边长。
    cell: f32,
    pointer: (f32, f32),
    /// 正按着鼠标挖（真）或填。
    brush: Option<bool>,
    last: Option<(u8, u8)>,
    view: CastingView,
    /// 开炉后过了几秒。
    seconds: f32,
}

impl CastingScreen {
    pub fn new(size: (f32, f32), view: CastingView) -> Self {
        let (cols, rows) = (f32::from(view.width), Self::rows(&view) as f32);
        let room = ((size.0 - 4.0 * PAD) / cols).min((size.1 - 190.0) / rows);
        let cell = room.floor().clamp(6.0, 16.0);
        let w = (cols * cell + 2.0 * PAD).max(380.0);
        let h = rows * cell + 176.0;
        let rect = Rect::new(
            ((size.0 - w) / 2.0).max(0.0).floor(),
            ((size.1 - h) / 2.0).max(0.0).floor(),
            w,
            h,
        );
        Self {
            size,
            rect,
            cell,
            pointer: (-1.0, -1.0),
            brush: None,
            last: None,
            view,
            seconds: 0.0,
        }
    }

    /// 换上新内容，鼠标状态不变。
    pub fn show(&mut self, view: CastingView, seconds: f32) {
        self.view = view;
        self.seconds = seconds;
    }

    fn rows(view: &CastingView) -> usize {
        view.cells.len() / usize::from(view.width).max(1)
    }

    fn bed(&self) -> Rect {
        let (w, h) = (
            f32::from(self.view.width) * self.cell,
            Self::rows(&self.view) as f32 * self.cell,
        );
        let x = self.rect.x + ((self.rect.w - w) / 2.0).floor();
        Rect::new(x, self.rect.y + 58.0, w, h)
    }

    fn cell_at(&self, (px, py): (f32, f32)) -> Option<(u8, u8)> {
        let bed = self.bed();
        bed.contains(px, py).then(|| {
            let at = |d: f32| (d / self.cell) as u8;
            (at(px - bed.x), at(py - bed.y))
        })
    }

    /// 按钮：位置、能不能按、文字、动作。
    fn controls(&self) -> Vec<(Rect, bool, String, Option<CastingCmd>)> {
        let v = &self.view;
        let (x, w) = (self.rect.x + PAD, self.rect.w - 2.0 * PAD);
        let mut out = Vec::new();
        let n = v.tabs.len().max(1) as f32;
        for (i, name) in v.tabs.iter().enumerate() {
            let r = Rect::new(x + w / n * i as f32, self.rect.y + 28.0, w / n - 4.0, 24.0);
            out.push((r, i != v.tab, name.clone(), Some(CastingCmd::Tab(i))));
        }
        let y = self.bed().bottom() + 8.0;
        let small = |i: f32| Rect::new(x + w - 60.0 + 32.0 * i, y, 28.0, 24.0);
        out.push((small(0.0), true, "-".into(), Some(CastingCmd::Tin(false))));
        out.push((small(1.0), true, "+".into(), Some(CastingCmd::Tin(true))));
        let y = self.rect.bottom() - 34.0;
        let quarter = w / 4.0;
        let row = [
            (v.ready, "ui.casting.pour", Some(CastingCmd::Pour)),
            (v.learned, "ui.casting.recall", Some(CastingCmd::Recall)),
            (true, "ui.casting.smooth", Some(CastingCmd::Smooth)),
            (true, "ui.label.close", None),
        ];
        for (i, (on, label, cmd)) in row.into_iter().enumerate() {
            let r = Rect::new(x + quarter * i as f32, y, quarter - 4.0, 26.0);
            out.push((r, on, tr(label), cmd));
        }
        out
    }

    /// 从上一格连到这一格，拖得快也不断。
    fn paint(&mut self, to: (u8, u8), open: bool) -> Vec<UiAction> {
        let (mut x, mut y) = self.last.unwrap_or(to);
        let mut out = Vec::new();
        loop {
            out.push(UiAction::Casting(CastingCmd::Dig((x, y), open)));
            if (x, y) == to {
                break;
            }
            // 先走远的那个方向，一次只跨一边，槽才连得上。
            if x.abs_diff(to.0) >= y.abs_diff(to.1) {
                x = if to.0 > x { x + 1 } else { x - 1 };
            } else {
                y = if to.1 > y { y + 1 } else { y - 1 };
            }
        }
        self.last = Some(to);
        out
    }

    pub fn event(&mut self, ev: &UiEvent) -> Vec<UiAction> {
        match *ev {
            UiEvent::Key(Key::Escape | Key::Inventory) => return vec![UiAction::Closed],
            UiEvent::Move { x, y } => {
                self.pointer = (x, y);
                if let (Some(open), Some(to)) = (self.brush, self.cell_at((x, y))) {
                    if self.last != Some(to) {
                        return self.paint(to, open);
                    }
                }
            }
            UiEvent::Release { .. } => (self.brush, self.last) = (None, None),
            UiEvent::Press { button, .. } => {
                if let Some(to) = self.cell_at(self.pointer) {
                    let i = usize::from(to.1) * usize::from(self.view.width) + usize::from(to.0);
                    // 左键点已挖开的格是填回，右键总是填回。
                    let open = button == Button::Left
                        && self.view.cells.get(i) != Some(&CastCell::Channel);
                    self.brush = Some(open);
                    return self.paint(to, open);
                }
                let (px, py) = self.pointer;
                for (r, on, _, cmd) in self.controls() {
                    if on && button == Button::Left && r.contains(px, py) {
                        return vec![cmd.map_or(UiAction::Closed, UiAction::Casting)];
                    }
                }
            }
            _ => {}
        }
        Vec::new()
    }

    pub fn draw(&self, out: &mut DrawList) {
        out.fill(Rect::new(0.0, 0.0, self.size.0, self.size.1), SCRIM);
        panel(out, self.rect, &tr("ui.casting.title"));
        self.draw_bed(out);
        let v = &self.view;
        let (x, y) = (self.rect.x + PAD, self.bed().bottom() + 12.0);
        out.text(x, y, v.tin.as_str(), TEXT_SIZE, TEXT, Align::Left);
        for (i, line) in v.lines.iter().enumerate() {
            let last = i + 1 == v.lines.len();
            let color = if last && v.warn { WARN } else { TEXT_DIM };
            let at = y + 22.0 + 17.0 * i as f32;
            out.text(x, at, line.as_str(), TEXT_SIZE, color, Align::Left);
        }
        for (i, (r, on, label, _)) in self.controls().into_iter().enumerate() {
            let hover = r.contains(self.pointer.0, self.pointer.1);
            button(out, r, &label, hover, on || i == v.tab);
            if i == v.tab {
                out.frame(r, ACCENT, 2.0);
            }
        }
    }

    fn draw_bed(&self, out: &mut DrawList) {
        let (bed, c) = (self.bed(), self.cell);
        let cols = usize::from(self.view.width).max(1);
        let square = |i: usize| {
            let (x, y) = ((i % cols) as f32, (i / cols) as f32);
            Rect::new(bed.x + x * c, bed.y + y * c, c, c)
        };
        for (i, kind) in self.view.cells.iter().enumerate() {
            let r = square(i);
            let sand = SAND[(i % cols * 7 + i / cols * 5) % 3 % 2];
            out.fill(r, [sand, CHANNEL, MOLD][*kind as usize]);
            let above = i.checked_sub(cols).map(|a| self.view.cells[a]);
            // 上沿一道暗边，看得出是凹下去的。
            if *kind != CastCell::Sand && above == Some(CastCell::Sand) {
                out.fill(Rect::new(r.x, r.y, c, 2.0), Color(0, 0, 0, 90));
            }
        }
        let front = self.seconds * FLOW_SPEED;
        for (i, steps) in &self.view.flow {
            let age = front - *steps as f32;
            if age >= 0.0 {
                out.fill(square(usize::from(*i)), metal(age));
            }
        }
        if let Some((x, y)) = self.cell_at(self.pointer) {
            let i = usize::from(y) * cols + usize::from(x);
            out.frame(square(i), Color(255, 255, 255, 150), 1.0);
        }
        out.frame(bed, PANEL_EDGE, 2.0);
    }
}

#[cfg(test)]
mod tests;
