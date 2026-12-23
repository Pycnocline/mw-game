//! 流程图的输入：拖动、缩放、展开、换做法、换目标。

use mw_items::flow::Node;
use mw_items::Inventory;

use super::layout::CARD_W;
use super::{Camera, FlowView, Scene, COUNTS, HEADER};
use crate::draw::Rect;
use crate::input::{Button, Key, UiEvent};
use crate::ui_audio::UiSound;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Control {
    Back,
    Fewer,
    More,
    All,
    Fit,
    Close,
}

/// 顶栏右侧的按钮。
pub(super) fn buttons(size: (f32, f32), back: bool) -> Vec<(Control, Rect)> {
    let mut right = size.0 - 8.0;
    let mut out = Vec::new();
    for (c, w) in [
        (Control::Close, 24.0),
        (Control::Fit, 64.0),
        (Control::All, 72.0),
        (Control::More, 24.0),
        (Control::Fewer, 24.0),
        (Control::Back, 48.0),
    ] {
        if c != Control::Back || back {
            right -= w;
            out.push((c, Rect::new(right, 11.0, w, 24.0)));
            right -= 6.0;
        }
    }
    out
}

pub(super) struct CardParts {
    pub icon: Rect,
    /// 展开与收起，压在卡片左边缘。
    pub toggle: Rect,
}

pub(super) fn card_parts(r: Rect) -> CardParts {
    CardParts {
        icon: Rect::new(r.x + 8.0, r.y + 22.0, 28.0, 28.0),
        toggle: Rect::new(r.x - 9.0, r.y + r.h / 2.0 - 9.0, 18.0, 18.0),
    }
}

impl FlowView {
    /// 换做法的按钮。只有一种做法又默认就走它时不显示。
    pub(super) fn switch_rect(&self, node: &Node, r: Rect) -> Option<Rect> {
        let ways = self.book.ways(node.res).len();
        let choice = ways > 1 || (ways == 1 && self.book.default_way(node.res).is_none());
        choice.then(|| Rect::new(r.x + CARD_W - 50.0, r.y + 3.0, 46.0, 15.0))
    }

    fn world(&self, c: Camera) -> (f32, f32) {
        (
            (self.pointer.0 - c.x) / c.zoom,
            (self.pointer.1 - c.y) / c.zoom,
        )
    }

    pub(super) fn card_at(&self, s: &Scene) -> Option<usize> {
        if self.pointer.1 < HEADER || self.drag.is_some() {
            return None;
        }
        let (x, y) = self.world(s.camera);
        let hit = s.layout.cards.iter().find(|(_, r)| r.contains(x, y));
        hit.map(|c| c.0)
    }

    /// 返回 `true` 表示关掉流程图。
    pub(crate) fn event(&mut self, ev: &UiEvent, inv: &Inventory) -> bool {
        match *ev {
            UiEvent::Key(Key::Escape | Key::Inventory | Key::Recipes) => {
                self.sounds.push(UiSound::Back);
                return true;
            }
            UiEvent::Key(Key::Backspace) => self.go_back(),
            UiEvent::Move { x, y } => {
                if let (Some(from), Some(c)) = (self.drag, self.camera.as_mut()) {
                    c.x += x - from.0;
                    c.y += y - from.1;
                    self.drag = Some((x, y));
                }
                self.pointer = (x, y);
            }
            UiEvent::Release { .. } => self.drag = None,
            UiEvent::Scroll(d) => self.zoom(d, inv),
            UiEvent::Press { button, .. } => return self.press(button, inv),
            _ => {}
        }
        false
    }

    /// 以指针处为中心缩放。
    fn zoom(&mut self, d: i32, inv: &Inventory) {
        let mut c = self.scene(inv).camera;
        let (wx, wy) = self.world(c);
        let factor = if d < 0 { 1.15 } else { 1.0 / 1.15 };
        c.zoom = (c.zoom * factor).clamp(0.2, 2.5);
        c.x = self.pointer.0 - wx * c.zoom;
        c.y = self.pointer.1 - wy * c.zoom;
        self.camera = Some(c);
    }

    fn go_back(&mut self) {
        if let Some(res) = self.back.pop() {
            self.retarget(res);
            self.sounds.push(UiSound::Back);
        }
    }

    fn press(&mut self, button: Button, inv: &Inventory) -> bool {
        let (px, py) = self.pointer;
        if py < HEADER {
            let hit = buttons(self.size, !self.back.is_empty())
                .into_iter()
                .find(|(_, r)| r.contains(px, py));
            return hit.is_some_and(|(c, _)| self.control(c, inv));
        }
        let s = self.scene(inv);
        let (x, y) = self.world(s.camera);
        for &(at, r) in &s.layout.cards {
            let node = &s.graph.nodes[at];
            if !node.inputs.is_empty() && card_parts(r).toggle.contains(x, y) {
                self.toggle(&s, at, r);
                return false;
            }
            if !r.contains(x, y) {
                continue;
            }
            if button == Button::Right {
                if node.res != self.target {
                    self.back.push(self.target);
                    self.retarget(node.res);
                    self.sounds.push(UiSound::Click);
                }
                return false;
            }
            if self.switch_rect(node, r).is_some_and(|b| b.contains(x, y)) {
                let next = self.book.next_way(node.res, node.way);
                self.choices.insert(node.res, next);
                self.keep(&s, at, r);
                self.sounds.push(UiSound::Tab);
                return false;
            }
        }
        self.camera = Some(s.camera);
        self.drag = Some(self.pointer);
        false
    }

    fn toggle(&mut self, s: &Scene, at: usize, r: Rect) {
        let res = s.graph.nodes[at].res;
        if self.all {
            // 从“全部展开”里收起一项：其余保持展开。
            self.toggled.clear();
            let shut = self.expanded(&s.graph);
            self.all = false;
            let now = self.expanded(&s.graph);
            for (i, n) in s.graph.nodes.iter().enumerate() {
                if shut[i] != now[i] {
                    self.toggled.insert(n.res);
                }
            }
        }
        let added = !self.toggled.remove(&res);
        if added {
            self.toggled.insert(res);
        }
        self.sounds.push(UiSound::Toggle(added));
        self.keep(s, at, r);
    }

    /// 排版变了以后让点过的卡片留在原处。
    fn keep(&mut self, before: &Scene, at: usize, r: Rect) {
        let res = before.graph.nodes[at].res;
        let mut c = before.camera;
        self.camera = Some(c);
        let graph = self.graph(&Inventory::new(0));
        let layout = super::layout::layout(&graph, &self.expanded(&graph));
        let now = layout.cards.iter().find(|k| graph.nodes[k.0].res == res);
        if let Some(&(_, n)) = now {
            c.x += (r.x - n.x) * c.zoom;
            c.y += (r.y - n.y) * c.zoom;
            self.camera = Some(c);
        }
    }

    fn control(&mut self, control: Control, inv: &Inventory) -> bool {
        let now = COUNTS.iter().position(|&n| n == self.count).unwrap_or(0);
        match control {
            Control::Close => {
                self.sounds.push(UiSound::Back);
                return true;
            }
            Control::Back => self.go_back(),
            Control::Fewer => {
                let next = COUNTS[now.saturating_sub(1)];
                self.sounds.push(if next != self.count {
                    UiSound::Click
                } else {
                    UiSound::Denied
                });
                self.count = next;
            }
            Control::More => {
                let next = COUNTS[(now + 1).min(COUNTS.len() - 1)];
                self.sounds.push(if next != self.count {
                    UiSound::Click
                } else {
                    UiSound::Denied
                });
                self.count = next;
            }
            Control::All => {
                self.all = !self.all;
                self.toggled.clear();
                self.camera = None;
                self.sounds.push(UiSound::Toggle(self.all));
            }
            Control::Fit => {
                self.camera = Some(self.fit(&self.scene(inv).layout, 0.2));
                self.sounds.push(UiSound::Click);
            }
        }
        false
    }
}
