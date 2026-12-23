//! 按当前界面画到绘制清单上；常驻查询栏与外观由 `ui_dock.rs` 处理。

use mw_items::PlayerInv;

use crate::draw::DrawList;
use crate::machine::MachineModel;
use crate::ui::{Data, Screen, Ui};

impl Ui {
    /// 只画打开的界面，不画快捷栏和准星。外壳另有常驻界面时使用。
    pub(crate) fn screen_draw(
        &self,
        data: &Data,
        player: &PlayerInv,
        machine: Option<&dyn MachineModel>,
        out: &mut DrawList,
    ) {
        match &self.screen {
            Screen::Hud => {
                // 外壳自己画快捷栏时也走这里，准星信息卡不能只在 `draw` 里画。
                if let Some(card) = &self.look {
                    crate::look_card::draw(card, data.items, self.size, out);
                }
            }
            Screen::Inventory(s) => s.draw(data, player, out),
            Screen::Creative(s) => s.draw(data, player, out),
            Screen::Machine(s) => {
                if let Some(m) = machine {
                    s.draw(data, player, m, out)
                }
            }
            Screen::Recipes(s) => {
                let scoped = self.scope.scoped_recipes(data.recipes);
                let scoped_data = Data {
                    items: data.items,
                    recipes: &scoped,
                };
                s.draw(&scoped_data, &player.inv, out)
            }
            Screen::Label(s) => s.draw(out),
            Screen::External => {}
            Screen::List(s) => s.draw(data.items, out),
            Screen::Form(s) => s.draw(data.items, out),
            Screen::Route(s) => s.draw(data.items, out),
            Screen::Frequency(s) => s.draw(data.items, player, out),
            Screen::Tank(s) => s.draw(out),
            Screen::Site(s) => s.draw(out),
            Screen::Disposal(s) => s.draw(out),
            Screen::Casting(s) => s.draw(out),
            Screen::Vault(s) => s.draw(data.items, player, out),
            Screen::Drive(s) => s.draw(data.items, out),
            Screen::Cabinet(s) => s.draw(data.items, out),
            Screen::Pattern(s) => s.draw(data.items, out),
            Screen::Providers(s) => s.draw(data.items, out),
            Screen::Order(s) => s.draw(data.items, out),
            Screen::Menu(s) => s.draw(out),
            Screen::Quick(s) => s.draw(out),
        }
    }
}
