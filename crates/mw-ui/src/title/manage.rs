//! 标题菜单世界管理面板：健康徽标、重命名、复制、备份、恢复与二次确认删除。
//!
//! 本模块不触碰文件系统或墙钟，只维护面板交互状态并产出 [`TitleAction`]。

use super::manage_types::WorldEntry;
use crate::input::{Button, Key, UiEvent};
use crate::title::TitleAction;
use crate::ui_audio::UiSound;

pub(super) const VISIBLE_ROWS: usize = 5;
pub(super) const ROW_H: f32 = 28.0;
pub(super) const ROW_GAP: f32 = 4.0;
const MAX_INPUT_CHARS: usize = 64;

pub(super) enum Prompt {
    None,
    Rename {
        buf: String,
    },
    /// 删除确认：只需点击确认按钮，不再要求输入标识。
    DeleteConfirm,
}

pub(super) struct WorldManager {
    pub worlds: Vec<WorldEntry>,
    pub selected: usize,
    pub(super) backup_idx: usize,
    pub(super) scroll: usize,
    pub(super) prompt: Prompt,
    pub(super) size: (f32, f32),
    pub(super) pointer: (f32, f32),
    pub status: Option<String>,
    sounds: Vec<UiSound>,
}

impl WorldManager {
    pub(super) fn new(size: (f32, f32)) -> Self {
        Self {
            worlds: Vec::new(),
            selected: 0,
            backup_idx: 0,
            scroll: 0,
            prompt: Prompt::None,
            size,
            pointer: (0.0, 0.0),
            status: None,
            sounds: Vec::new(),
        }
    }

    pub(super) fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    pub(super) fn set_size(&mut self, size: (f32, f32)) {
        self.size = size;
    }

    pub(super) fn set_worlds(&mut self, worlds: Vec<WorldEntry>) {
        let prev = self.current().map(|w| w.slug.clone());
        self.worlds = worlds;
        self.selected = prev
            .as_deref()
            .and_then(|slug| self.worlds.iter().position(|w| w.slug == slug))
            .unwrap_or(0)
            .min(self.worlds.len().saturating_sub(1));
        self.reset_backup_to_latest();
        self.ensure_visible();
        if self.worlds.is_empty() {
            self.prompt = Prompt::None;
        }
    }

    pub(super) fn select_slug(&mut self, slug: &str) {
        if let Some(i) = self.worlds.iter().position(|w| w.slug == slug) {
            self.selected = i;
            self.reset_backup_to_latest();
            self.ensure_visible();
        }
    }

    pub(super) fn is_editing(&self) -> bool {
        !matches!(self.prompt, Prompt::None)
    }

    /// 是否正在输入文字（删除确认不需要打字）。
    pub(super) fn is_typing(&self) -> bool {
        matches!(self.prompt, Prompt::Rename { .. })
    }

    pub(super) fn current(&self) -> Option<&WorldEntry> {
        self.worlds.get(self.selected)
    }

    pub(super) fn current_backup(&self) -> Option<&str> {
        let w = self.current()?;
        w.backups.get(self.backup_idx).map(String::as_str)
    }

    fn reset_backup_to_latest(&mut self) {
        let len = self.current().map_or(0, |w| w.backups.len());
        self.backup_idx = len.saturating_sub(1);
    }

    fn submit_prompt(&mut self) -> Vec<TitleAction> {
        let Some(world) = self.current() else {
            self.prompt = Prompt::None;
            return vec![];
        };
        let slug = world.slug.clone();
        match &self.prompt {
            Prompt::Rename { buf } => {
                let new_name = buf.trim().to_owned();
                if new_name.is_empty() {
                    self.sounds.push(UiSound::Denied);
                    return vec![];
                }
                self.prompt = Prompt::None;
                self.sounds.push(UiSound::Click);
                vec![TitleAction::RenameWorld { slug, new_name }]
            }
            Prompt::DeleteConfirm => {
                // 动作层仍带确认标识作为存档层的防误删校验，由界面代填。
                let confirm_slug = slug.clone();
                self.prompt = Prompt::None;
                self.sounds.push(UiSound::Click);
                vec![TitleAction::DeleteWorld { slug, confirm_slug }]
            }
            Prompt::None => vec![],
        }
    }

    /// 处理事件，返回 `(动作列表, 是否退出世界管理页)`。
    pub(super) fn event(&mut self, ev: &UiEvent) -> (Vec<TitleAction>, bool) {
        match *ev {
            UiEvent::Move { x, y } => self.pointer = (x, y),
            UiEvent::Scroll(d) if !self.is_editing() => {
                let max = self.worlds.len().saturating_sub(VISIBLE_ROWS) as i32;
                self.scroll = (self.scroll as i32 + d.signum()).clamp(0, max) as usize;
            }
            UiEvent::Key(Key::Escape) => {
                self.sounds.push(UiSound::Back);
                if self.is_editing() {
                    self.prompt = Prompt::None;
                    return (vec![], false);
                }
                return (vec![], true);
            }
            UiEvent::Key(Key::Enter) if self.is_typing() => return (self.submit_prompt(), false),
            // 删除必须点确认按钮，回车不会误删。
            UiEvent::Key(Key::Enter) if self.is_editing() => {
                self.sounds.push(UiSound::Denied);
                return (vec![], false);
            }
            UiEvent::Key(Key::Enter) => {
                let open = self.current().map(|w| TitleAction::OpenWorld {
                    slug: w.slug.clone(),
                });
                self.sounds.push(if open.is_some() {
                    UiSound::Click
                } else {
                    UiSound::Denied
                });
                return (open.into_iter().collect(), false);
            }
            UiEvent::Key(Key::Backspace) => {
                if let Prompt::Rename { buf } = &mut self.prompt {
                    buf.pop();
                }
            }
            UiEvent::Char(c) if !c.is_control() => {
                if let Prompt::Rename { buf } = &mut self.prompt {
                    if buf.chars().count() < MAX_INPUT_CHARS {
                        buf.push(c);
                    }
                }
            }
            UiEvent::Key(Key::Up) if !self.is_editing() && self.selected > 0 => {
                self.selected -= 1;
                self.reset_backup_to_latest();
                self.ensure_visible();
            }
            UiEvent::Key(Key::Down)
                if !self.is_editing() && self.selected + 1 < self.worlds.len() =>
            {
                self.selected += 1;
                self.reset_backup_to_latest();
                self.ensure_visible();
            }
            UiEvent::Press {
                button: Button::Left,
                ..
            } => return self.click(),
            _ => {}
        }
        (vec![], false)
    }

    fn click(&mut self) -> (Vec<TitleAction>, bool) {
        let (x, y) = self.pointer;
        let (back, confirm, cancel) = self.footer_rects();
        if self.is_editing() {
            if confirm.contains(x, y) {
                return (self.submit_prompt(), false);
            }
            if cancel.contains(x, y) {
                self.sounds.push(UiSound::Back);
                self.prompt = Prompt::None;
            }
            return (vec![], false);
        }
        if back.contains(x, y) {
            self.sounds.push(UiSound::Back);
            return (vec![], true);
        }
        if self.folder_rect().contains(x, y) {
            self.sounds.push(UiSound::Click);
            return (vec![TitleAction::OpenSaveFolder], false);
        }
        let end = (self.scroll + VISIBLE_ROWS).min(self.worlds.len());
        for (vis, idx) in (self.scroll..end).enumerate() {
            if self.row_rect(vis).contains(x, y) {
                self.selected = idx;
                self.reset_backup_to_latest();
                self.sounds.push(UiSound::Click);
                return (vec![], false);
            }
        }
        let (prev_b, next_b) = self.backup_nav_rects();
        if let Some(w) = self.current() {
            if prev_b.contains(x, y) {
                if !w.backups.is_empty() && self.backup_idx > 0 {
                    self.backup_idx -= 1;
                    self.sounds.push(UiSound::Click);
                } else {
                    self.sounds.push(UiSound::Denied);
                }
                return (vec![], false);
            }
            if next_b.contains(x, y) {
                if self.backup_idx + 1 < w.backups.len() {
                    self.backup_idx += 1;
                    self.sounds.push(UiSound::Click);
                } else {
                    self.sounds.push(UiSound::Denied);
                }
                return (vec![], false);
            }
        }
        let actions = self.action_rects();
        let Some(hit_action) = actions.iter().position(|r| r.contains(x, y)) else {
            return (vec![], false);
        };
        let Some(world) = self.current().cloned() else {
            self.sounds.push(UiSound::Denied);
            return (vec![], false);
        };
        match hit_action {
            0 => {
                self.sounds.push(UiSound::Click);
                return (vec![TitleAction::OpenWorld { slug: world.slug }], false);
            }
            1 => {
                self.sounds.push(UiSound::Click);
                self.prompt = Prompt::Rename {
                    buf: world.display_name,
                };
            }
            2 => {
                self.sounds.push(UiSound::Click);
                return (vec![TitleAction::CopyWorld { slug: world.slug }], false);
            }
            3 => {
                self.sounds.push(UiSound::Click);
                return (vec![TitleAction::BackupWorld { slug: world.slug }], false);
            }
            4 => {
                if let Some(backup) = self.current_backup().map(str::to_owned) {
                    self.sounds.push(UiSound::Click);
                    return (
                        vec![TitleAction::RestoreBackup {
                            slug: world.slug,
                            backup,
                        }],
                        false,
                    );
                }
                self.sounds.push(UiSound::Denied);
            }
            5 => {
                self.sounds.push(UiSound::Click);
                self.prompt = Prompt::DeleteConfirm;
            }
            _ => {}
        }
        (vec![], false)
    }
}
