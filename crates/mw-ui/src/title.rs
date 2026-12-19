//! 标题主菜单：新建世界、继续游戏、世界管理、设置、退出。
//!
//! 与暂停菜单一样只产出动作，不碰世界和存档；世界列表与是否有存档由调用方告知。

mod create;
mod manage;
mod manage_draw;

pub use manage::{WorldEntry, WorldHealthBadge};

use crate::draw::{Align, DrawList, Rect};
use crate::input::{Button, Key, UiEvent};
use crate::menu::{Menu, Page};
use crate::settings::Settings;
use crate::theme::*;
use crate::widgets::button;
use create::CreatePage;
use manage::WorldManager;

/// 标题菜单交给游戏处理的结果。
#[derive(Clone, Debug, PartialEq)]
pub enum TitleAction {
    /// 创建并进入新世界。`seed_text` 是玩家在新建页输入的种子文字，留空表示随机；
    /// 数字与文字怎么换成种子由调用方决定。
    CreateWorld {
        /// 玩家输入的种子文字，已去掉首尾空白。
        seed_text: String,
    },
    /// 载入最近一次游玩的世界。
    Continue,
    /// 重命名世界显示名。
    RenameWorld {
        /// 目标世界标识。
        slug: String,
        /// 新的显示名。
        new_name: String,
    },
    /// 复制世界存档。
    CopyWorld {
        /// 源世界标识。
        slug: String,
    },
    /// 手动创建世界备份。
    BackupWorld {
        /// 目标世界标识。
        slug: String,
    },
    /// 从指定备份恢复世界。
    RestoreBackup {
        /// 目标世界标识。
        slug: String,
        /// 要恢复的备份目录名。
        backup: String,
    },
    /// 二次确认后删除世界存档。
    DeleteWorld {
        /// 目标世界标识。
        slug: String,
        /// 玩家输入的确认标识，必须与 `slug` 一致。
        confirm_slug: String,
    },
    /// 设置改动，随时生效。
    SettingsChanged(Settings),
    /// 离开设置页，调用方应把设置落盘。
    SettingsDone(Settings),
    /// 退出游戏。
    Exit,
}

const ITEMS: [&str; 5] = [
    "ui.title.new_world",
    "ui.title.continue",
    "ui.title.manage",
    "ui.title.settings",
    "ui.title.exit",
];
const WIDTH: f32 = 260.0;
const ROW: f32 = 34.0;
const GAP: f32 = 10.0;

pub struct Title {
    menu: Menu,
    manage: WorldManager,
    create: CreatePage,
    in_create: bool,
    in_settings: bool,
    in_manage: bool,
    has_save: bool,
    size: (f32, f32),
    pointer: (f32, f32),
}

impl Title {
    pub fn new(size: (f32, f32), settings: Settings, has_save: bool) -> Self {
        let mut menu = Menu::new(size, settings);
        menu.page = Page::Settings;
        Self {
            menu,
            manage: WorldManager::new(size),
            create: CreatePage::new(size),
            in_create: false,
            in_settings: false,
            in_manage: false,
            has_save,
            size,
            pointer: (0.0, 0.0),
        }
    }

    /// 附带世界列表摘要构建标题菜单。
    pub fn with_worlds(mut self, worlds: Vec<WorldEntry>) -> Self {
        self.set_worlds(worlds);
        self
    }

    /// 更新世界管理列表并同步 `has_save`。
    pub fn set_worlds(&mut self, worlds: Vec<WorldEntry>) {
        self.has_save = !worlds.is_empty();
        self.manage.set_worlds(worlds);
    }

    /// 设置世界管理页底部的状态或结果提示。
    pub fn set_status(&mut self, status: Option<String>) {
        self.manage.status = status;
    }

    /// 按世界标识选中世界管理列表中的条目。
    pub fn set_selected_world(&mut self, slug: &str) {
        self.manage.select_slug(slug);
    }

    /// 当前是否处于文本框编辑状态（重命名或删除确认输入）。
    pub fn is_text_editing(&self) -> bool {
        self.in_create || (self.in_manage && self.manage.is_editing())
    }

    pub fn set_size(&mut self, size: (f32, f32)) {
        self.size = size;
        self.menu.set_size(size);
        self.manage.set_size(size);
        self.create.set_size(size);
    }

    pub fn settings(&self) -> &Settings {
        &self.menu.settings
    }

    fn row(&self, i: usize) -> Rect {
        let top = (self.size.1 * 0.36).floor();
        Rect::new(
            ((self.size.0 - WIDTH) / 2.0).floor(),
            top + i as f32 * (ROW + GAP),
            WIDTH,
            ROW,
        )
    }

    fn enabled(&self, i: usize) -> bool {
        i != 1 || self.has_save
    }

    fn hit(&self) -> Option<usize> {
        (0..ITEMS.len()).find(|&i| self.row(i).contains(self.pointer.0, self.pointer.1))
    }

    pub fn event(&mut self, ev: &UiEvent) -> Vec<TitleAction> {
        if self.in_settings {
            let mut out = Vec::new();
            let changed = (self.menu.event(ev).iter())
                .any(|a| matches!(a, crate::UiAction::SettingsChanged(_)));
            if changed {
                out.push(TitleAction::SettingsChanged(self.menu.settings.clone()));
            }
            // 设置页的“返回”和 Esc 会把页面切回暂停菜单主页：此时回到标题。
            if self.menu.page == Page::Main {
                self.menu.page = Page::Settings;
                self.in_settings = false;
                out.push(TitleAction::SettingsDone(self.menu.settings.clone()));
            }
            return out;
        }
        if self.in_create {
            let (actions, close) = self.create.event(ev);
            if close {
                self.in_create = false;
            }
            return actions;
        }
        if self.in_manage {
            let (actions, close) = self.manage.event(ev);
            if close {
                self.in_manage = false;
            }
            return actions;
        }
        match *ev {
            UiEvent::Move { x, y } => {
                self.pointer = (x, y);
                vec![]
            }
            UiEvent::Press {
                button: Button::Left,
                ..
            } => match self.hit().filter(|&i| self.enabled(i)) {
                Some(0) => {
                    self.open_create();
                    vec![]
                }
                Some(1) => vec![TitleAction::Continue],
                Some(2) => {
                    self.in_manage = true;
                    vec![]
                }
                Some(3) => {
                    self.in_settings = true;
                    vec![]
                }
                Some(4) => vec![TitleAction::Exit],
                _ => vec![],
            },
            UiEvent::Key(Key::Enter) if self.has_save => vec![TitleAction::Continue],
            UiEvent::Key(Key::Enter) => {
                self.open_create();
                vec![]
            }
            _ => vec![],
        }
    }

    fn open_create(&mut self) {
        self.create.reset();
        self.in_create = true;
    }

    pub fn draw(&self, out: &mut DrawList) {
        if self.in_create {
            self.create.draw(out);
            return;
        }
        if self.in_settings {
            self.menu.draw(out);
            return;
        }
        if self.in_manage {
            self.manage.draw(out);
            return;
        }
        out.fill(Rect::new(0.0, 0.0, self.size.0, self.size.1), SCRIM);
        let mid = self.size.0 / 2.0;
        let top = (self.size.1 * 0.36).floor();
        out.text(mid, top - 92.0, "mw-game", 44.0, ACCENT, Align::Center);
        out.text(
            mid,
            top - 34.0,
            crate::i18n::tr("ui.title.subtitle"),
            TITLE_SIZE,
            TEXT_DIM,
            Align::Center,
        );
        for (i, key) in ITEMS.iter().enumerate() {
            let r = self.row(i);
            button(
                out,
                r,
                &crate::i18n::tr(key),
                r.contains(self.pointer.0, self.pointer.1),
                self.enabled(i),
            );
        }
    }
}
