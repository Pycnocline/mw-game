//! 标题主菜单：新建世界、继续游戏、多人联机、世界管理、设置、退出。
//!
//! 与暂停菜单一样只产出动作，不碰世界和存档；世界列表与是否有存档由调用方告知。

mod action;
mod connect;
#[cfg(test)]
mod connect_tests;
mod crash_banner;
#[cfg(test)]
mod crash_banner_tests;
mod create;
mod create_draw;
mod credits;
mod manage;
mod manage_draw;
mod nav;
mod pad;
mod trials;

pub use action::{ConnectMode, PackSelection, TitleAction, TrialGroup, WorldProfileKind};
pub use crash_banner::CrashBanner;
pub use manage::{WorldEntry, WorldHealthBadge};

use crate::draw::{Align, DrawList, Rect};
use crate::input::{Button, Key, UiEvent};
use crate::menu::{Menu, Page};
use crate::settings::Settings;
use crate::theme::*;
use crate::widgets::{button, draw_focus_ring};
use connect::ConnectPage;
use crash_banner::CrashBannerView;
use create::CreatePage;
use credits::CreditsPage;
use manage::WorldManager;
use trials::TrialsPage;

const ITEMS: [&str; 6] = [
    "ui.title.new_world",
    "ui.title.continue",
    "ui.title.multiplayer",
    "ui.title.manage",
    "ui.title.settings",
    "ui.title.exit",
];
/// 角落里的致谢按钮排在主菜单各项之后，键盘和手柄焦点按这个序号走到它。
const CREDITS: usize = ITEMS.len();
/// 左下角的功能试玩按钮，宿主给了场景才有。
const TRIALS: usize = CREDITS + 1;
const WIDTH: f32 = 260.0;
const ROW: f32 = 34.0;
const GAP: f32 = 10.0;

pub struct Title {
    menu: Menu,
    manage: WorldManager,
    create: CreatePage,
    connect: ConnectPage,
    credits: CreditsPage,
    trials: TrialsPage,
    crash: CrashBannerView,
    in_create: bool,
    in_connect: bool,
    in_credits: bool,
    in_trials: bool,
    in_settings: bool,
    in_manage: bool,
    has_save: bool,
    size: (f32, f32),
    pointer: (f32, f32),
    focus: Option<usize>,
}

impl Title {
    pub fn new(size: (f32, f32), settings: Settings, has_save: bool) -> Self {
        let mut menu = Menu::new(size, settings);
        menu.page = Page::Settings;
        Self {
            menu,
            manage: WorldManager::new(size),
            create: CreatePage::new(size),
            connect: ConnectPage::new(size),
            credits: CreditsPage::new(size),
            trials: TrialsPage::new(size),
            crash: CrashBannerView::new(size),
            in_create: false,
            in_connect: false,
            in_credits: false,
            in_trials: false,
            in_settings: false,
            in_manage: false,
            has_save,
            size,
            pointer: (0.0, 0.0),
            focus: None,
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

    /// 设置或清除标题页顶部的新崩溃报告提示横幅。
    pub fn set_crash_banner(&mut self, banner: Option<CrashBanner>) {
        self.crash.set_banner(banner);
    }

    /// 当前是否正在展示崩溃提示横幅。
    pub fn has_crash_banner(&self) -> bool {
        self.crash.banner().is_some()
    }

    /// 更新标题设置页声音分页列出的输出设备名称列表。
    pub fn set_audio_devices(&mut self, devices: Vec<String>) {
        self.menu.set_audio_devices(devices);
    }

    /// 设置标题设置页声音分页的设备切换或错误提示。
    pub fn set_audio_notice(&mut self, notice: Option<String>) {
        self.menu.set_audio_notice(notice);
    }

    /// 按世界标识选中世界管理列表中的条目。
    pub fn set_selected_world(&mut self, slug: &str) {
        self.manage.select_slug(slug);
    }

    /// 当前是否处于文本框编辑状态（新建种子、联机连接、重命名或删除确认输入）。
    pub fn is_text_editing(&self) -> bool {
        self.in_create
            || self.in_connect
            || (self.in_manage && self.manage.is_typing())
            || (self.in_settings && self.menu.typing())
    }

    pub fn set_size(&mut self, size: (f32, f32)) {
        self.size = size;
        self.menu.set_size(size);
        self.manage.set_size(size);
        self.create.set_size(size);
        self.connect.set_size(size);
        self.credits.set_size(size);
        self.trials.set_size(size);
        self.crash.set_size(size);
    }

    pub fn settings(&self) -> &Settings {
        &self.menu.settings
    }

    pub fn event(&mut self, ev: &UiEvent) -> Vec<TitleAction> {
        if self.in_settings {
            let mut out = Vec::new();
            let actions = self.menu.event(ev);
            if actions.contains(&crate::UiAction::OpenPerfTest) {
                return vec![TitleAction::PerfTest];
            }
            let changed =
                (actions.iter()).any(|a| matches!(a, crate::UiAction::SettingsChanged(_)));
            if changed {
                out.push(TitleAction::SettingsChanged(Box::new(
                    self.menu.settings.clone(),
                )));
            }
            // 设置页的“返回”和 Esc 会把页面切回暂停菜单主页：此时回到标题。
            if self.menu.page == Page::Main {
                self.menu.page = Page::Settings;
                self.in_settings = false;
                out.push(TitleAction::SettingsDone(Box::new(
                    self.menu.settings.clone(),
                )));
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
        if self.in_connect {
            let (actions, close) = self.connect.event(ev);
            if close {
                self.in_connect = false;
            }
            return actions;
        }
        if self.in_credits {
            self.in_credits = !self.credits.event(ev);
            return vec![];
        }
        if self.in_trials {
            let (actions, close) = self.trials.event(ev);
            self.in_trials = !close;
            return actions;
        }
        if self.in_manage {
            let (actions, close) = self.manage.event(ev);
            if close {
                self.in_manage = false;
            }
            return actions;
        }
        let (crash_actions, consumed) = self.crash.event(ev);
        if consumed {
            return crash_actions;
        }
        match *ev {
            UiEvent::Move { x, y } => {
                self.pointer = (x, y);
                self.focus = None;
                vec![]
            }
            UiEvent::Key(Key::Up | Key::Down) => {
                self.step_focus(*ev == UiEvent::Key(Key::Up));
                vec![]
            }
            UiEvent::Press {
                button: Button::Left,
                ..
            } => self.activate(self.hit()),
            UiEvent::Key(Key::Enter) if self.focus.is_some() => self.activate(self.focus),
            UiEvent::Key(Key::Enter) if self.has_save => vec![TitleAction::Continue],
            UiEvent::Key(Key::Enter) => {
                self.open_create();
                vec![]
            }
            _ => vec![],
        }
    }

    pub fn draw(&self, out: &mut DrawList) {
        out.look = self.settings().look();
        if self.in_create {
            self.create.draw(out);
            return;
        }
        if self.in_connect {
            self.connect.draw(out);
            return;
        }
        if self.in_settings {
            self.menu.draw(out);
            return;
        }
        if self.in_credits {
            self.credits.draw(out);
            return;
        }
        if self.in_trials {
            self.trials.draw(out);
            return;
        }
        if self.in_manage {
            self.manage.draw(out);
            return;
        }
        if self.crash.is_open() {
            self.crash.draw_modal(out);
            return;
        }
        out.fill(Rect::new(0.0, 0.0, self.size.0, self.size.1), SCRIM);
        self.crash.draw_banner(out);
        let mid = self.size.0 / 2.0;
        let top = (self.size.1 * 0.32).floor();
        // 标题压在深色遮罩上，不随外观换色。
        out.plain_text(mid, top - 92.0, "mw-game", 44.0, ACCENT, Align::Center);
        out.plain_text(
            mid,
            top - 34.0,
            crate::i18n::tr("ui.title.subtitle"),
            TITLE_SIZE,
            TEXT_DIM,
            Align::Center,
        );
        for (i, key) in ITEMS.iter().enumerate() {
            let r = self.row(i);
            let active = r.contains(self.pointer.0, self.pointer.1) || self.focus == Some(i);
            button(out, r, &crate::i18n::tr(key), active, self.enabled(i));
            if self.focus == Some(i) {
                draw_focus_ring(out, r);
            }
        }
        self.draw_corner_buttons(out);
    }
}
