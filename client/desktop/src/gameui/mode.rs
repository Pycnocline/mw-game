//! 游戏模式与玩家物品的存取：生存和创造各有一份背包，切换时互换。

use super::GameUi;
use crate::storage::PlayerLoadError;
use crate::survival::Mode;
use mw_items::{save, PlayerInv};
use mw_play::Survival;
use serde_json::{json, Value};

impl GameUi {
    /// 切换模式，背包随之互换。界面打开时不切换，避免指针上的物品丢失。
    pub fn toggle_mode(&mut self) -> Result<Mode, String> {
        if self.ui.wants_pointer() {
            return Err(mw_ui::i18n::tr("desk.mode.close_ui_first"));
        }
        self.mode = self.mode.other();
        std::mem::swap(&mut self.player, &mut self.other);
        self.player.sync(&self.items);
        Ok(self.mode)
    }

    pub fn items(&self) -> &mw_items::ItemRegistry {
        &self.items
    }

    /// 机器界面正在显示。
    pub fn machine_open(&self) -> bool {
        matches!(self.ui.screen, mw_ui::Screen::Machine(_))
    }

    /// 借出背包与规则，交给体素世界按生存规则推进一帧。
    pub fn with_survival<R>(&mut self, f: impl FnOnce(&mut Survival<'_>) -> R) -> R {
        f(&mut Survival {
            inv: &mut self.player,
            items: &self.items,
            mode: self.mode,
        })
    }

    /// 换掉另一个模式的背包，体素世界用自己的方块表生成创造背包。
    pub fn set_other_inventory(&mut self, kit: PlayerInv) {
        self.other = kit;
    }

    /// 补一条要交给游戏处理的动作，例如代码直接打开了某个界面。
    pub fn notify(&mut self, action: mw_ui::UiAction) {
        self.actions.push(action);
    }

    /// 新开一局：回到空背包的生存模式。
    #[cfg(test)]
    pub fn reset(&mut self) {
        self.mode = Mode::Survival;
        self.player = PlayerInv::new();
        self.other = crate::survival::creative_kit(&self.items);
        self.player.sync(&self.items);
    }

    pub fn snapshot(&self) -> String {
        let (survival, creative) = match self.mode {
            Mode::Survival => (&self.player, &self.other),
            Mode::Creative => (&self.other, &self.player),
        };
        json!({
            "version": 1,
            "mode": self.mode.key(),
            "survival": save::player_to_json(&self.items, survival),
            "creative": save::player_to_json(&self.items, creative),
        })
        .to_string()
    }

    /// 读取失败时保持原状。
    pub fn restore(&mut self, text: &str) -> Result<(), PlayerLoadError> {
        let v: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let field = |name: &str| {
            v[name]
                .as_str()
                .ok_or_else(|| mw_ui::i18n::tr_args("desk.mode.missing_field", &[("name", name)]))
        };
        let mode = Mode::from_key(field("mode")?)
            .ok_or_else(|| mw_ui::i18n::tr("desk.mode.unknown_mode"))?;
        let load = |name: &str| {
            let raw = field(name)?;
            save::player_from_json(&self.items, raw).map_err(|e| {
                if let Some(key) = missing_item(raw, &self.items) {
                    PlayerLoadError::MissingItem(key)
                } else {
                    PlayerLoadError::Corrupt(e.to_string())
                }
            })
        };
        let (survival, creative) = (load("survival")?, load("creative")?);
        (self.player, self.other) = match mode {
            Mode::Survival => (survival, creative),
            Mode::Creative => (creative, survival),
        };
        self.mode = mode;
        self.player.sync(&self.items);
        Ok(())
    }
}

// 只在反序列化失败时检查实际槽位，避免解析或匹配底层错误文案。
fn missing_item(raw: &str, items: &mw_items::ItemRegistry) -> Option<String> {
    let data: Value = serde_json::from_str(raw).ok()?;
    for section in ["inv", "upgrades", "back", "pack", "off"] {
        let Some(slots) = data[section]["slots"].as_array() else {
            continue;
        };
        for key in slots.iter().filter_map(|slot| slot["item"].as_str()) {
            if items.id(key).is_none() {
                return Some(key.to_owned());
            }
        }
    }
    None
}
