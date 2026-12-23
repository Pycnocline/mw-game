//! 新建世界页：输入种子（数字或文字，留空随机）、世界类型、地形与可选玩法包，确认后交给调用方创建。
//!
//! 只维护输入状态并产出 [`TitleAction::CreateWorld`]，种子文字怎么变成数字由调用方决定。

use crate::draw::Rect;
use crate::input::{Button, Key, UiEvent};
use crate::theme::*;
use crate::title::{PackSelection, TitleAction, WorldProfileKind};
use crate::ui_audio::UiSound;

/// 种子输入框最多容纳的字符数。
const MAX_SEED_CHARS: usize = 64;

impl super::Title {
    /// 新建页只展示宿主提供的包。每次打开时重新选中全部可用包。
    pub fn with_available_packs(mut self, mut available: PackSelection) -> Self {
        available.vault &= available.factory;
        self.create.available = available;
        self.create.reset();
        self
    }
}

pub(super) struct CreatePage {
    pub(super) buf: String,
    pub(super) profile: WorldProfileKind,
    pub(super) flat: bool,
    pub(super) available: PackSelection,
    pub(super) packs: PackSelection,
    pub(super) size: (f32, f32),
    pub(super) pointer: (f32, f32),
    pub(super) focus: Option<usize>,
    sounds: Vec<UiSound>,
}

impl CreatePage {
    pub(super) fn new(size: (f32, f32)) -> Self {
        Self {
            buf: String::new(),
            profile: WorldProfileKind::Stable,
            flat: false,
            available: PackSelection::default(),
            packs: PackSelection::default(),
            size,
            pointer: (0.0, 0.0),
            focus: None,
            sounds: Vec::new(),
        }
    }

    pub(super) fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    pub(super) fn set_size(&mut self, size: (f32, f32)) {
        self.size = size;
    }

    /// 打开页面时清空上次输入并重置为稳定世界与默认玩法包。
    pub(super) fn reset(&mut self) {
        self.buf.clear();
        self.profile = WorldProfileKind::Stable;
        self.flat = false;
        self.packs = self.available;
        self.focus = None;
    }

    pub(super) fn panel_rect(&self) -> Rect {
        let max_w = self.size.0.max(120.0);
        let w = (self.size.0 - 24.0).clamp(240.0, 540.0).min(max_w);
        let h = match self.available.indices().count() {
            0 => 256.0,
            1..=3 => 298.0,
            _ => 332.0,
        };
        Rect::new(
            ((self.size.0 - w) / 2.0).floor().max(0.0),
            ((self.size.1 - h) / 2.0).floor().max(0.0),
            w,
            h,
        )
    }

    pub(super) fn field(&self) -> Rect {
        let p = self.panel_rect();
        Rect::new(p.x + PAD, p.y + 72.0, p.w - 2.0 * PAD, 28.0)
    }

    pub(super) fn profile_button(&self) -> Rect {
        let p = self.panel_rect();
        Rect::new(p.x + PAD, p.y + 134.0, 200.0, 28.0)
    }

    pub(super) fn terrain_button(&self) -> Rect {
        let p = self.panel_rect();
        let left = self.profile_button().right() + 8.0;
        Rect::new(left, p.y + 134.0, p.right() - PAD - left, 28.0)
    }

    /// 废城探险的地图是固定的，没有地形可选。
    pub(super) fn can_pick_terrain(&self) -> bool {
        self.profile != WorldProfileKind::Expedition
    }

    fn toggle_terrain(&mut self) {
        if self.can_pick_terrain() {
            self.flat = !self.flat;
            self.sounds.push(UiSound::Toggle(self.flat));
        } else {
            self.sounds.push(UiSound::Denied);
        }
    }

    pub(super) fn pack_button(&self, index: usize) -> Rect {
        let p = self.panel_rect();
        let col = (index % 3) as f32;
        let row = (index / 3) as f32;
        let gap = 8.0;
        let bw = ((p.w - 2.0 * PAD - 2.0 * gap) / 3.0).floor();
        Rect::new(
            p.x + PAD + col * (bw + gap),
            p.y + 216.0 + row * 34.0,
            bw,
            28.0,
        )
    }

    pub(super) fn buttons(&self) -> (Rect, Rect) {
        let p = self.panel_rect();
        let y = p.bottom() - PAD - 28.0;
        let back = Rect::new(p.right() - PAD - 88.0, y, 88.0, 28.0);
        let create = Rect::new(back.x - 112.0, y, 104.0, 28.0);
        (create, back)
    }

    fn create(&self) -> Vec<TitleAction> {
        vec![TitleAction::CreateWorld {
            seed_text: self.buf.trim().to_owned(),
            profile: self.profile,
            flat: self.flat && self.can_pick_terrain(),
            packs: self.packs,
        }]
    }

    pub(super) fn pack_label(&self, index: usize) -> String {
        let name = crate::i18n::tr(PackSelection::label_key(index));
        let mark = crate::i18n::tr(if self.packs.get(index) {
            "ui.title.pack_on"
        } else {
            "ui.title.pack_off"
        });
        format!("{name}: {mark}")
    }

    /// 返回 `(动作, 是否退出本页)`。
    pub(super) fn event(&mut self, ev: &UiEvent) -> (Vec<TitleAction>, bool) {
        // 焦点顺序为世界类型、地形、可见玩法包、创建、返回。
        let create_idx = 2 + self.available.indices().count();
        let count = create_idx + 2;
        match *ev {
            UiEvent::Move { x, y } => {
                self.pointer = (x, y);
                self.focus = None;
            }
            UiEvent::Key(Key::Escape) => {
                self.sounds.push(UiSound::Back);
                return (vec![], true);
            }
            UiEvent::Key(Key::Up | Key::Left) => {
                self.focus = Some(self.focus.map_or(create_idx, |i| (i + count - 1) % count));
            }
            UiEvent::Key(Key::Down | Key::Right | Key::Tab) => {
                self.focus = Some(self.focus.map_or(create_idx, |i| (i + 1) % count));
            }
            UiEvent::Key(Key::Enter) => match self.focus {
                Some(0) => {
                    self.profile = self.profile.next();
                    self.sounds.push(UiSound::Click);
                }
                Some(1) => self.toggle_terrain(),
                Some(i) if i == create_idx + 1 => {
                    self.sounds.push(UiSound::Back);
                    return (vec![], true);
                }
                Some(i) if i < create_idx => {
                    if let Some(index) = self.available.indices().nth(i - 2) {
                        self.packs.toggle(index);
                        self.sounds.push(UiSound::Toggle(self.packs.get(index)));
                    }
                }
                _ => {
                    self.sounds.push(UiSound::Click);
                    return (self.create(), false);
                }
            },
            UiEvent::Key(Key::Backspace) => {
                self.buf.pop();
            }
            UiEvent::Char(c) if !c.is_control() && self.buf.chars().count() < MAX_SEED_CHARS => {
                self.buf.push(c);
            }
            UiEvent::Press {
                button: Button::Left,
                ..
            } => {
                let (create, back) = self.buttons();
                let profile_btn = self.profile_button();
                let (x, y) = self.pointer;
                if profile_btn.contains(x, y) {
                    self.profile = self.profile.next();
                    self.sounds.push(UiSound::Click);
                    return (vec![], false);
                }
                if self.terrain_button().contains(x, y) {
                    self.toggle_terrain();
                    return (vec![], false);
                }
                for (slot, index) in self.available.indices().enumerate() {
                    if self.pack_button(slot).contains(x, y) {
                        self.packs.toggle(index);
                        self.sounds.push(UiSound::Toggle(self.packs.get(index)));
                        return (vec![], false);
                    }
                }
                if create.contains(x, y) {
                    self.sounds.push(UiSound::Click);
                    return (self.create(), false);
                }
                if back.contains(x, y) {
                    self.sounds.push(UiSound::Back);
                    return (vec![], true);
                }
            }
            _ => {}
        }
        (vec![], false)
    }
}
