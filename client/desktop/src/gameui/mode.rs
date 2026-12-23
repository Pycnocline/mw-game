//! 游戏模式与玩家物品的存取：生存和创造各有一份背包，切换时互换。

use super::GameUi;
use crate::survival::Mode;
use mw_items::PlayerInv;
use mw_play::{PlayerLoadError, Survival};

impl GameUi {
    /// 切换模式，背包随之互换。界面打开时不切换，避免指针上的物品丢失。
    pub fn toggle_mode(&mut self) -> Result<Mode, String> {
        if self.ui.wants_pointer() {
            return Err(mw_ui::i18n::tr("desk.mode.close_ui_first"));
        }
        Ok(self.host.toggle_mode())
    }

    /// 联机：装上服务端发来的背包，返回其选中的快捷栏格。数据与物品表不符时保持原背包。
    pub fn adopt_server_inventory(&mut self, data: &[u8], creative: bool) -> Result<usize, String> {
        let inv = mw_play::decode_server_inventory(&self.items, data)?;
        let selected = inv.selected;
        let mode = if creative {
            Mode::Creative
        } else {
            Mode::Survival
        };
        self.host.adopt_server(mode, inv);
        Ok(selected)
    }

    /// 联机：取走界面自上次以来对主背包做的操作。
    pub fn take_slot_ops(&mut self) -> Vec<mw_ui::slot_ops::SlotOp> {
        self.ui.take_slot_ops()
    }

    /// 死亡时关掉还开着的窗口，走和按 Esc 一样的收尾。暂停菜单留着。
    pub fn close_for_death(&mut self) {
        // 配方查询层和窗口各要一次，给足三次。
        for _ in 0..3 {
            if matches!(self.ui.screen, mw_ui::Screen::Hud | mw_ui::Screen::Menu(_)) {
                return;
            }
            let data = mw_ui::Data {
                items: &self.items,
                recipes: &self.recipes,
            };
            let escape = mw_ui::UiEvent::Key(mw_ui::Key::Escape);
            let got = self.ui.event(&escape, &data, self.host.inv_mut(), None);
            self.actions.extend(got);
        }
        self.ui.close();
        self.actions.push(mw_ui::UiAction::Closed);
    }

    /// 当前模式背包。
    pub fn player(&self) -> &PlayerInv {
        self.host.inv()
    }

    /// 当前模式背包，可写。测试里直接摆放物品用。
    #[cfg(test)]
    pub fn player_mut(&mut self) -> &mut PlayerInv {
        self.host.inv_mut()
    }

    pub fn items(&self) -> &mw_items::ItemRegistry {
        &self.items
    }

    /// 背包、机器、库网终端或创造物品栏界面正在显示（有格子面板的窗口）。
    pub fn window_open(&self) -> bool {
        matches!(
            self.ui.screen,
            mw_ui::Screen::Inventory(_)
                | mw_ui::Screen::Machine(_)
                | mw_ui::Screen::Creative(_)
                | mw_ui::Screen::Vault(_)
        )
    }

    /// 机器界面正在显示。
    pub fn machine_open(&self) -> bool {
        matches!(self.ui.screen, mw_ui::Screen::Machine(_))
    }

    /// 借出背包与规则，交给体素世界按生存规则推进一帧。
    pub fn with_survival<R>(&mut self, f: impl FnOnce(&mut Survival<'_>) -> R) -> R {
        f(&mut self.host.survival())
    }

    /// 换掉另一个模式的背包，体素世界用自己的方块表生成创造背包。
    pub fn set_other_inventory(&mut self, kit: PlayerInv) {
        self.host.set_other(kit);
    }

    /// 补一条要交给游戏处理的动作，例如代码直接打开了某个界面。
    pub fn notify(&mut self, action: mw_ui::UiAction) {
        self.actions.push(action);
    }

    /// 新开一局：回到空背包的生存模式。
    #[cfg(test)]
    pub fn reset(&mut self) {
        self.host.reset(crate::survival::creative_kit(&self.items));
    }

    /// 玩家载荷文本，格式见 `PlayerHost::encode`。
    pub fn snapshot(&self) -> String {
        self.host.encode()
    }

    /// 读取失败时保持原状。
    pub fn restore(&mut self, text: &str) -> Result<(), PlayerLoadError> {
        self.host.decode(text)
    }
}
