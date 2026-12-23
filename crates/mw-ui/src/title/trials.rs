//! 功能试玩页：先选类别，再点场景交出它的标识。场景怎么搭、怎么分类由宿主决定。
//!
//! 场景的名称和说明按 `ui.trial.<标识>.name|desc` 语言包键取，
//! 类别按 `ui.trial.group.<标识>.name|desc` 取。

use super::{Title, TitleAction, TrialGroup};
use crate::draw::{Align, DrawList, Rect};
use crate::input::{Button, Key, UiEvent};
use crate::theme::*;
use crate::ui_audio::UiSound;
use crate::widgets::{button, draw_focus_ring, panel, scrollbar};

const ROW: f32 = 40.0;
const GAP: f32 = 4.0;

impl Title {
    /// 附带分好类的功能试玩场景，左下角随之出现入口。
    pub fn with_trials(mut self, groups: Vec<TrialGroup>) -> Self {
        self.trials.set_groups(groups);
        self
    }
}

pub(super) struct TrialsPage {
    size: (f32, f32),
    pointer: (f32, f32),
    groups: Vec<TrialGroup>,
    /// 打开着的类别；没有时列出全部类别。
    open: Option<usize>,
    scroll: usize,
    focus: usize,
    sounds: Vec<UiSound>,
}

impl TrialsPage {
    pub(super) fn new(size: (f32, f32)) -> Self {
        Self {
            size,
            pointer: (0.0, 0.0),
            groups: Vec::new(),
            open: None,
            scroll: 0,
            focus: 0,
            sounds: Vec::new(),
        }
    }

    pub(super) fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    pub(super) fn set_groups(&mut self, groups: Vec<TrialGroup>) {
        self.groups = groups;
        self.reset();
    }

    pub(super) fn is_empty(&self) -> bool {
        self.groups.is_empty()
    }

    pub(super) fn set_size(&mut self, size: (f32, f32)) {
        self.size = size;
        self.follow();
    }

    pub(super) fn reset(&mut self) {
        self.open = None;
        (self.scroll, self.focus) = (0, 0);
    }

    fn opened(&self) -> Option<&TrialGroup> {
        self.open.map(|i| &self.groups[i])
    }

    /// 当前这一层的行数。
    fn len(&self) -> usize {
        self.opened().map_or(self.groups.len(), |g| g.trials.len())
    }

    fn panel_rect(&self) -> Rect {
        let max_w = self.size.0.max(120.0);
        let max_h = self.size.1.max(200.0);
        let w = (self.size.0 - 24.0).clamp(240.0, 560.0).min(max_w);
        let h = (self.size.1 - 24.0).max(200.0).min(max_h);
        Rect::new(
            ((self.size.0 - w) / 2.0).floor().max(0.0),
            ((self.size.1 - h) / 2.0).floor().max(0.0),
            w,
            h,
        )
    }

    fn back_rect(&self) -> Rect {
        let p = self.panel_rect();
        Rect::new(p.right() - PAD - 88.0, p.bottom() - PAD - 26.0, 88.0, 26.0)
    }

    fn visible(&self) -> usize {
        let room = self.panel_rect().h - 28.0 - 26.0 - 2.0 * PAD;
        ((room / (ROW + GAP)) as usize).max(1)
    }

    /// 第 `slot` 个可见行。
    fn row(&self, slot: usize) -> Rect {
        let p = self.panel_rect();
        let bar = if self.len() > self.visible() {
            10.0
        } else {
            0.0
        };
        let y = p.y + 28.0 + slot as f32 * (ROW + GAP);
        Rect::new(p.x + PAD, y, (p.w - 2.0 * PAD - bar).max(120.0), ROW)
    }

    /// 让焦点行留在可见范围内。
    fn follow(&mut self) {
        let visible = self.visible();
        let last = self.len().saturating_sub(visible);
        self.scroll = self
            .scroll
            .clamp((self.focus + 1).saturating_sub(visible), self.focus);
        self.scroll = self.scroll.min(last);
    }

    fn hit(&self) -> Option<usize> {
        (0..self.visible())
            .find(|&slot| self.row(slot).contains(self.pointer.0, self.pointer.1))
            .map(|slot| self.scroll + slot)
            .filter(|&i| i < self.len())
    }

    /// 点中一行：类别层进入该类，场景层交出场景标识。
    fn choose(&mut self, i: usize) -> Vec<TitleAction> {
        let Some(group) = self.opened() else {
            if i < self.groups.len() {
                self.open = Some(i);
                (self.scroll, self.focus) = (0, 0);
                self.sounds.push(UiSound::Click);
            }
            return vec![];
        };
        let id = group.trials.get(i).copied();
        if let Some(id) = id {
            self.sounds.push(UiSound::Click);
            return vec![TitleAction::OpenTrial { id }];
        }
        vec![]
    }

    /// 返回上一层；已经在类别层时返回真，表示关闭本页。
    fn back(&mut self) -> bool {
        self.sounds.push(UiSound::Back);
        let Some(group) = self.open.take() else {
            return true;
        };
        (self.scroll, self.focus) = (0, group);
        self.follow();
        false
    }

    /// 返回要交给宿主的动作，以及是否关闭本页。
    pub(super) fn event(&mut self, ev: &UiEvent) -> (Vec<TitleAction>, bool) {
        let last = self.len().saturating_sub(1);
        match *ev {
            UiEvent::Move { x, y } => {
                self.pointer = (x, y);
                if let Some(i) = self.hit() {
                    self.focus = i;
                }
            }
            UiEvent::Scroll(d) => {
                let max = self.len().saturating_sub(self.visible()) as i64;
                self.scroll = (self.scroll as i64 + i64::from(d)).clamp(0, max) as usize;
            }
            UiEvent::Key(Key::Up) => {
                self.focus = self.focus.saturating_sub(1);
                self.follow();
            }
            UiEvent::Key(Key::Down) => {
                self.focus = (self.focus + 1).min(last);
                self.follow();
            }
            UiEvent::Key(Key::Enter) => return (self.choose(self.focus), false),
            UiEvent::Key(Key::Escape) => return (vec![], self.back()),
            UiEvent::Press {
                button: Button::Left,
                ..
            } => {
                if let Some(i) = self.hit() {
                    return (self.choose(i), false);
                }
                if self.back_rect().contains(self.pointer.0, self.pointer.1) {
                    return (vec![], self.back());
                }
            }
            _ => {}
        }
        (vec![], false)
    }

    pub(super) fn draw(&self, out: &mut DrawList) {
        out.fill(Rect::new(0.0, 0.0, self.size.0, self.size.1), SCRIM);
        let p = self.panel_rect();
        let mut title = crate::i18n::tr("ui.title.trials").to_string();
        if let Some(group) = self.opened() {
            let name = crate::i18n::tr(&format!("ui.trial.group.{}.name", group.id));
            title = format!("{title} · {name}");
        }
        panel(out, p, &title);
        let shown = (0..self.len()).skip(self.scroll).take(self.visible());
        for (slot, i) in shown.enumerate() {
            let r = self.row(slot);
            button(out, r, "", i == self.focus, true);
            let (key, count) = match self.opened() {
                Some(group) => (format!("ui.trial.{}", group.trials[i]), None),
                None => {
                    let group = &self.groups[i];
                    let key = format!("ui.trial.group.{}", group.id);
                    (key, Some(group.trials.len()))
                }
            };
            let name = crate::i18n::tr(&format!("{key}.name"));
            let desc = crate::i18n::tr(&format!("{key}.desc"));
            out.text(r.x + PAD, r.y + 6.0, name, TITLE_SIZE, TEXT, Align::Left);
            out.text(
                r.x + PAD,
                r.y + 23.0,
                desc,
                TEXT_SIZE,
                TEXT_DIM,
                Align::Left,
            );
            if let Some(count) = count {
                let at = (r.right() - PAD, r.y + 14.0);
                let text = format!("{count} ›");
                out.text(at.0, at.1, text, TITLE_SIZE, TEXT_DIM, Align::Right);
            }
            if i == self.focus {
                draw_focus_ring(out, r);
            }
        }
        if self.len() > self.visible() {
            let track = Rect::new(
                p.right() - PAD - 6.0,
                p.y + 28.0,
                6.0,
                self.visible() as f32 * (ROW + GAP) - GAP,
            );
            scrollbar(out, track, self.scroll, self.len(), self.visible(), false);
        }
        let back = self.back_rect();
        let hover = back.contains(self.pointer.0, self.pointer.1);
        button(out, back, &crate::i18n::tr("ui.manage.back"), hover, true);
    }
}
