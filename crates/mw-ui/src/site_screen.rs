//! 站点页：几行状态和一列按钮，给基因实验室这类站点用。
//!
//! 界面不认识站点规则。外壳给出已本地化的行与按钮文字，点按钮只回报序号
//! （[`UiAction::SitePress`]），页面不关，外壳执行后重新摆页。
//! 行太多放不下时只显示一屏，用滚轮或翻页键滚动。

mod draw;

use crate::action::UiAction;
use crate::draw::{Align, DrawList, Rect};
use crate::input::{Button, Key, UiEvent};
use crate::machine::Tone;
use crate::site_diagram::{self, Layer};
use crate::site_grid;
use crate::theme::*;
use crate::ui_audio::UiSound;

const WIDTH: f32 = 360.0;
const ROW_H: f32 = 20.0;
const BTN_H: f32 = 26.0;
const GAP: f32 = 4.0;
const BAR_W: f32 = 8.0;
/// 行很多时至少显示这么多行。
const MIN_ROWS: usize = 4;
/// 有分层图时先给文字留这么多行，其余给图。
const ROWS_BY_DIAGRAM: usize = 8;
/// 按钮超过这么多时排成两列，窗口加宽。
const ONE_COLUMN: usize = 10;
const WIDE: f32 = 460.0;

fn columns(buttons: usize) -> usize {
    if buttons > ONE_COLUMN {
        2
    } else {
        1
    }
}

/// `room` 高里显示几行；放不下时留一行给“第几行 / 共几行”。
fn rows_in(room: f32, rows: usize) -> usize {
    let fit = (room / ROW_H).max(0.0) as usize;
    if rows <= fit {
        rows
    } else {
        fit.saturating_sub(1).max(MIN_ROWS).min(rows)
    }
}

/// 窗口矩形与一屏行数。
fn layout(size: (f32, f32), rows: usize, buttons: usize, grid: usize) -> (Rect, usize) {
    // 按钮行数，加一行“关闭”。
    let rest = buttons - grid;
    let lines_of_buttons = rest.div_ceil(columns(rest)) + 1;
    let fixed =
        28.0 + site_grid::height(grid) + lines_of_buttons as f32 * (BTN_H + GAP) + 2.0 * PAD;
    let width = if columns(rest) > 1 { WIDE } else { WIDTH };
    let shown = rows_in(size.1 - fixed, rows);
    let lines = shown + usize::from(shown < rows);
    let h = fixed + lines as f32 * ROW_H;
    let rect = Rect::new(
        ((size.0 - width) / 2.0).floor().max(0.0),
        ((size.1 - h) / 2.0).floor().max(0.0),
        width,
        h,
    );
    (rect, shown)
}

pub struct SiteScreen {
    title: String,
    rows: Vec<String>,
    /// 每行状态的性质；缺省或 [`Tone::Quiet`] 的行不画色块。
    tones: Vec<Tone>,
    layers: Vec<Layer>,
    /// 分层图一格画多大。
    cell: f32,
    buttons: Vec<String>,
    /// 开头这么多个按钮是盘面格子，排成正方形。
    grid: usize,
    rect: Rect,
    /// 一屏显示的行数，以及第一行的序号。
    shown: usize,
    first: usize,
    size: (f32, f32),
    pointer: (f32, f32),
    focus: Option<usize>,
    dragging_scroll: bool,
    sounds: Vec<UiSound>,
}

impl SiteScreen {
    pub fn new(size: (f32, f32), title: String, rows: Vec<String>, buttons: Vec<String>) -> Self {
        let (rect, shown) = layout(size, rows.len(), buttons.len(), 0);
        Self {
            title,
            rows,
            tones: Vec::new(),
            layers: Vec::new(),
            cell: 0.0,
            buttons,
            grid: 0,
            rect,
            shown,
            first: 0,
            size,
            pointer: (0.0, 0.0),
            focus: None,
            dragging_scroll: false,
            sounds: Vec::new(),
        }
    }

    /// 取出并清空本页待播放的界面音效事件。
    pub fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    /// 状态列表右侧的滚动条轨道矩形。
    pub fn scrollbar_track(&self) -> Rect {
        Rect::new(
            self.rect.right() - PAD - BAR_W,
            self.rect.y + 28.0,
            BAR_W,
            (self.shown as f32 * ROW_H).max(0.0),
        )
    }

    fn jump_scroll(&mut self, y: f32) {
        let track = self.scrollbar_track();
        let max_first = self.rows.len().saturating_sub(self.shown);
        if max_first == 0 || track.h <= 0.0 {
            return;
        }
        let frac = ((y - track.y) / track.h).clamp(0.0, 1.0);
        self.first = (frac * max_first as f32).round() as usize;
    }

    fn move_focus(&mut self, delta: isize) {
        let count = self.buttons.len() + 1;
        let next = match self.focus {
            None if delta >= 0 => 0,
            None => count - 1,
            Some(i) => (i as isize + delta).rem_euclid(count as isize) as usize,
        };
        self.focus = Some(next);
    }

    /// 把开头 `cells` 个按钮排成盘面。要在分层图之前调。
    pub(crate) fn set_grid(&mut self, cells: usize) {
        self.grid = cells.min(self.buttons.len());
        (self.rect, self.shown) = layout(self.size, self.rows.len(), self.buttons.len(), self.grid);
    }

    pub(crate) fn set_tones(&mut self, tones: Vec<Tone>) {
        self.tones = tones;
    }

    /// 在文字行和按钮之间放一张分层图，窗口跟着变高并保持居中。
    /// 图太大就缩小，再放不下就少显示几行文字，按钮始终留在屏幕里。
    pub(crate) fn set_layers(&mut self, layers: Vec<Layer>) {
        let text = self.rows_bottom() - self.rect.y - 28.0;
        let room = self.size.1 - (self.rect.h - text) - PAD;
        let least = self.rows.len().min(ROWS_BY_DIAGRAM + 1) as f32 * ROW_H;
        let width = self.rect.w - 2.0 * PAD;
        self.cell = site_diagram::fit(&layers, width, room - least);
        let extra = site_diagram::height(&layers, width, self.cell);
        self.layers = layers;
        self.shown = rows_in(room - extra, self.rows.len());
        self.first = self.first.min(self.rows.len() - self.shown);
        let shrunk = text - (self.rows_bottom() - self.rect.y - 28.0);
        self.rect.h += extra + PAD - shrunk;
        self.rect.y = ((self.size.1 - self.rect.h) / 2.0).floor().max(0.0);
    }

    fn rows_bottom(&self) -> f32 {
        let lines = self.shown + usize::from(self.shown < self.rows.len());
        self.rect.y + 28.0 + lines as f32 * ROW_H
    }

    fn scroll(&mut self, by: i64) {
        let max = (self.rows.len() - self.shown) as i64;
        self.first = (self.first as i64 + by).clamp(0, max) as usize;
    }

    pub(crate) fn keep_pointer(&mut self, old: &Self) {
        self.pointer = old.pointer;
        // 同一页刷新时滚动位置也保留。
        if self.title == old.title {
            self.first = old.first.min(self.rows.len() - self.shown);
            self.focus = old.focus.filter(|&i| i <= self.buttons.len());
        }
    }

    /// 第 `i` 个按钮的矩形；序号等于按钮数时是“关闭”。
    pub fn button_rect(&self, i: usize) -> Rect {
        let mut top = self.rows_bottom() + PAD;
        if !self.layers.is_empty() {
            top += site_diagram::height(&self.layers, self.rect.w - 2.0 * PAD, self.cell) + PAD;
        }
        let full = self.rect.w - 2.0 * PAD;
        let left = self.rect.x + PAD;
        if i < self.grid {
            return site_grid::rect(i, self.grid, left, top, full);
        }
        top += site_grid::height(self.grid);
        let i = i - self.grid;
        let n = self.buttons.len() - self.grid;
        let cols = columns(n);
        // “关闭”独占最后一行。
        let (line, col, w) = if i >= n {
            (n.div_ceil(cols), 0, full)
        } else {
            let w = (full - GAP * (cols - 1) as f32) / cols as f32;
            (i / cols, i % cols, w)
        };
        Rect::new(
            self.rect.x + PAD + col as f32 * (w + GAP),
            top + line as f32 * (BTN_H + GAP),
            w,
            BTN_H,
        )
    }

    pub fn event(&mut self, ev: &UiEvent) -> Vec<UiAction> {
        match *ev {
            UiEvent::Key(Key::Escape) => {
                self.sounds.push(UiSound::Back);
                return vec![UiAction::Closed];
            }
            UiEvent::Key(Key::Enter) => {
                return match self.focus {
                    Some(i) if i < self.buttons.len() => {
                        self.sounds.push(UiSound::Click);
                        vec![UiAction::SitePress(i)]
                    }
                    _ => {
                        self.sounds.push(UiSound::Back);
                        vec![UiAction::Closed]
                    }
                };
            }
            UiEvent::Key(Key::Tab | Key::Right) => self.move_focus(1),
            UiEvent::Key(Key::Left) => self.move_focus(-1),
            UiEvent::Move { x, y } => {
                self.pointer = (x, y);
                if self.dragging_scroll {
                    self.jump_scroll(y);
                }
            }
            UiEvent::Release {
                button: Button::Left,
            } => self.dragging_scroll = false,
            UiEvent::Scroll(d) => self.scroll(i64::from(d)),
            UiEvent::Key(Key::Up) => self.scroll(-1),
            UiEvent::Key(Key::Down) => self.scroll(1),
            UiEvent::Key(Key::PrevPage) => self.scroll(-(self.shown as i64)),
            UiEvent::Key(Key::NextPage) => self.scroll(self.shown as i64),
            UiEvent::Press {
                button: Button::Left,
                ..
            } => {
                let (x, y) = self.pointer;
                if self.shown < self.rows.len() && self.scrollbar_track().contains(x, y) {
                    self.dragging_scroll = true;
                    self.jump_scroll(y);
                    return vec![];
                }
                let hit = (0..=self.buttons.len()).find(|&i| self.button_rect(i).contains(x, y));
                match hit {
                    Some(i) if i == self.buttons.len() => {
                        self.sounds.push(UiSound::Back);
                        return vec![UiAction::Closed];
                    }
                    Some(i) => {
                        self.focus = Some(i);
                        self.sounds.push(UiSound::Click);
                        return vec![UiAction::SitePress(i)];
                    }
                    None => {}
                }
            }
            _ => {}
        }
        vec![]
    }
}

#[cfg(test)]
mod tests;
