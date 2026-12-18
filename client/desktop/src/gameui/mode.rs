//! 游戏模式与玩家物品的存取：生存和创造各有一份背包，切换时互换。

use super::GameUi;
use crate::survival::{self, Mode};
use mw_items::{save, PlayerInv};
use mw_play::Survival;
use mw_scene::world::World;
use serde_json::{json, Value};

impl GameUi {
    /// 切换模式，背包随之互换。界面打开时不切换，避免指针上的物品丢失。
    pub fn toggle_mode(&mut self) -> Result<Mode, String> {
        if self.ui.wants_pointer() {
            return Err("请先关闭界面再切换模式".into());
        }
        self.mode = self.mode.other();
        std::mem::swap(&mut self.player, &mut self.other);
        self.player.sync(&self.items);
        Ok(self.mode)
    }

    /// 放置或拆除。生存里放置消耗手上的物品，拆除的方块进背包。
    pub fn edit(&mut self, world: &mut World, remove: bool) -> Result<(), String> {
        let (mode, items) = (self.mode, &self.items);
        if remove {
            survival::mine(mode, world, &mut self.player, items)
        } else {
            survival::place(mode, world, &mut self.player, items)
        }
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
    pub fn reset(&mut self) {
        self.mode = Mode::Survival;
        self.player = PlayerInv::new();
        self.other = survival::creative_kit(&self.items);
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
    pub fn restore(&mut self, text: &str) -> Result<(), String> {
        let v: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let field = |name: &str| v[name].as_str().ok_or_else(|| format!("缺少 {name}"));
        let mode = Mode::from_key(field("mode")?).ok_or("未知的游戏模式")?;
        let load = |name: &str| {
            save::player_from_json(&self.items, field(name)?).map_err(|e| e.to_string())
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
