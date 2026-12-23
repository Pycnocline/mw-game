//! 暂停菜单与各子页的绘制入口。

use super::{Menu, Page};
use crate::draw::{Align, DrawList, Rect};
use crate::theme::*;
use crate::widgets::{button, draw_focus_ring, panel};

/// 窄屏/手机视口（< 520pt）隐藏底部纯键盘功能键提示（#2037）。
const HINT_MIN_WIDTH: f32 = 520.0;

impl Menu {
    /// 绘制当前暂停菜单或设置/按键/实验子页。
    pub fn draw(&self, out: &mut DrawList) {
        out.look = self.settings.look();
        out.fill(Rect::new(0.0, 0.0, self.size.0, self.size.1), SCRIM);
        let (px, py) = self.pointer;
        match self.page {
            Page::Main => {
                let items = self.main_items();
                let c = self.column(items.len());
                panel(out, c, &crate::i18n::tr("ui.menu.title"));
                for (i, key) in items.iter().enumerate() {
                    let r = self.row(items.len(), i);
                    let active = r.contains(px, py) || self.main_focus == Some(i);
                    button(out, r, &crate::i18n::tr(key), active, true);
                    if self.main_focus == Some(i) {
                        draw_focus_ring(out, r);
                    }
                }
                let hint_y = c.bottom() + 8.0;
                if self.size.0 >= HINT_MIN_WIDTH && hint_y + TEXT_SIZE <= self.size.1 - 4.0 {
                    // 压在深色遮罩上，不随外观换色。
                    out.plain_text(
                        c.x + c.w / 2.0,
                        hint_y,
                        crate::keybinds::function_hint(&self.settings.keys),
                        TEXT_SIZE,
                        TEXT_DIM,
                        Align::Center,
                    );
                }
            }
            Page::Settings => self
                .settings_page
                .draw(self.size, self.pointer, &self.settings, out),
            Page::Keys => self.keys.draw(self.size, self.pointer, &self.settings, out),
            Page::PadBinds => self
                .pad_binds
                .draw(self.size, self.pointer, &self.settings, out),
            Page::Lab => self.draw_lab(out),
        }
    }
}
