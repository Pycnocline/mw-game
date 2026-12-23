//! 标题主菜单及其子页面的绘制入口。

use super::{Title, ITEMS};
use crate::draw::{Align, Color, DrawList, Rect};
use crate::theme::*;
use crate::widgets::{button, draw_focus_ring};

/// 标题文字背后的半透明衬底与投影色，确保正午亮天空下依然清晰锐利。
const TITLE_BACKING: Color = Color(10, 14, 18, 128);
const TITLE_SHADOW: Color = Color(0, 0, 0, 185);

impl Title {
    /// 绘制当前激活的标题页面或主菜单。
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
        draw_hero_title(out, mid, top);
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

/// 绘制带柔和衬底与清晰投影的主标题与副标题，避免亮天空背景发飘。
fn draw_hero_title(out: &mut DrawList, mid: f32, top: f32) {
    let title_y = top - 92.0;
    let sub_y = top - 34.0;
    let sub = crate::i18n::tr("ui.title.subtitle");
    let plate_w = (crate::widgets::text_width(&sub) + 48.0).clamp(240.0, 420.0);
    let plate = Rect::new(mid - plate_w / 2.0, title_y - 10.0, plate_w, 86.0);
    out.fill(plate, TITLE_BACKING);
    out.fill(
        Rect::new(plate.x + 12.0, plate.bottom() - 2.0, plate.w - 24.0, 2.0),
        ACCENT_DIM,
    );
    // 标题压在深色遮罩与衬底上，不随外观换色。
    out.plain_text(
        mid + 2.0,
        title_y + 2.0,
        "mw-game",
        44.0,
        TITLE_SHADOW,
        Align::Center,
    );
    out.plain_text(mid, title_y, "mw-game", 44.0, ACCENT, Align::Center);
    out.plain_text(
        mid + 1.0,
        sub_y + 1.0,
        &sub,
        TITLE_SIZE,
        TITLE_SHADOW,
        Align::Center,
    );
    out.plain_text(mid, sub_y, &sub, TITLE_SIZE, TEXT_DIM, Align::Center);
}
