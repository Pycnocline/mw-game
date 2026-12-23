//! 轮盘、交互菜单、动作搜索在桌面这边的打开与执行。
#![forbid(unsafe_code)]

use super::Play;
use mw_items::ItemId;
use mw_keymap::{Scene, Target, Trigger};
use mw_ui::i18n::tr;
use mw_ui::keybinds::Action;
use mw_ui::{interact_entry, QuickEntry, UiEvent};
use std::time::Duration;

impl Play {
    /// 只在游玩中（鼠标已捕获、没开界面）弹出。
    fn may_pop(&self) -> bool {
        self.locked && !self.vui.ui.open()
    }

    /// 弹出页已经换上：放开鼠标，并挡掉这次按键自带的文字。
    fn popped(&mut self) {
        self.overlay.swallow_keys();
        self.sync_cursor();
    }

    pub(super) fn open_wheel(&mut self) {
        if self.may_pop() {
            self.vui.ui.ui.open_wheel();
            self.sync_cursor();
        }
    }

    pub(super) fn open_palette(&mut self) {
        if self.may_pop() {
            self.vui.ui.ui.open_palette();
            self.popped();
        }
    }

    /// 只列对准星指着的东西能做的事。
    pub(super) fn open_interact(&mut self) {
        if !self.may_pop() {
            return;
        }
        let Some(Looked {
            title,
            item,
            target,
        }) = self.looked_at.clone()
        else {
            self.push_notice_for(tr("key.interact.none"), Duration::from_secs(2));
            return;
        };
        let mut entries = vec![
            interact_entry(Action::Use, "key.interact.use"),
            interact_entry(Action::PickBlock, "key.interact.pick"),
        ];
        if item.is_some() && self.vui.ui.ui.has_recipes() {
            entries.push(interact_entry(Action::Recipes, "key.interact.how"));
            let mut uses = interact_entry(Action::Recipes, "key.interact.uses");
            uses.id = USES.into();
            entries.push(uses);
        }
        // 扩展给这个方块登记的项排在通用项后面。
        entries.extend(
            self.extensions
                .block_items(&target.block)
                .map(|a| QuickEntry {
                    id: a.id.clone(),
                    label: tr(&a.name),
                    hint: String::new(),
                }),
        );
        self.interact_item = item;
        self.vui.ui.ui.open_interact(title, entries);
        self.popped();
    }

    /// 执行弹出页里选中的动作。
    pub(super) fn run_action(&mut self, id: &str) {
        // 交互菜单里的配方项针对指着的东西，不是打开总的配方页。
        let target = self.interact_item.take();
        if let Some(item) = target {
            if id == Action::Recipes.id() || id == USES {
                self.vui.ui.open_recipes_for(item, id == USES);
                return;
            }
        }
        let Some(action) = Action::from_id(id) else {
            self.fire_extension(id);
            return;
        };
        match Some(action) {
            Some(Action::Inventory) => self.ui_key(mw_ui::Key::Inventory),
            Some(Action::Recipes) => self.ui_key(mw_ui::Key::Recipes),
            Some(Action::SwapHands) => self.ui_key(mw_ui::Key::SwapHands),
            Some(Action::Use) => self.use_pressed = true,
            Some(Action::PickBlock) => self.pick = true,
            Some(Action::Fullscreen) => self.toggle_fullscreen(),
            other => match other.and_then(super::binds::canonical) {
                Some(k) => {
                    self.press_key(k, None, false, true);
                    self.press_key(k, None, false, false);
                }
                None => self.push_notice(tr("key.run.unavailable")),
            },
        }
    }

    /// 按键绑在扩展动作上时触发它；返回是否已经用掉这个键。
    pub(super) fn extension_key(&mut self, chord: &str, down: bool) -> bool {
        if !self.may_pop() {
            return false;
        }
        let keys = self.vui.ui.ui.settings.keys.keymap();
        let plain = mw_keymap::split_chord(chord).3;
        let scenes = [Scene::Play, Scene::Global];
        let hit = keys
            .lookup(chord, &scenes)
            .or_else(|| keys.lookup(plain, &scenes));
        // 自带动作优先，走原来的路。
        let Some(id) = hit
            .filter(|a| Action::from_id(&a.id).is_none())
            .map(|a| a.id.clone())
        else {
            return false;
        };
        if down {
            self.fire_extension(&id);
        }
        true
    }

    /// 把“动作被触发”交给订阅它的扩展。
    fn fire_extension(&mut self, id: &str) {
        let trigger = Trigger {
            action: id.to_string(),
            target: self.looked_at.as_ref().map(|l| l.target.clone()),
        };
        if !self.extensions.fire(&trigger) {
            self.push_notice(tr("key.run.unavailable"));
        }
    }

    /// 界面类动作走界面事件。
    fn ui_key(&mut self, key: mw_ui::Key) {
        self.vui.ui.push_events([UiEvent::Key(key)]);
    }
}

/// 交互菜单里“查能做什么”的临时 id。
const USES: &str = "mw:interact_uses";

/// 准星指着的东西。
#[derive(Clone)]
pub(super) struct Looked {
    title: String,
    item: Option<ItemId>,
    target: Target,
}

impl Looked {
    pub(super) fn new(title: String, item: Option<ItemId>, block: String, pos: [i32; 3]) -> Self {
        Self {
            title,
            item,
            target: Target { block, pos },
        }
    }
}
