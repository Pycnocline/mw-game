//! 游戏模式与玩家物品的存取：生存和创造各有一份背包，切换时互换。

use super::GameUi;
use crate::survival::{self, Mode};
use mw_items::{save, PlayerInv};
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
