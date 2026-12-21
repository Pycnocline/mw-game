//! 小窗口布局：几种窗口大小乘几种界面缩放，菜单、设置各页、按键页和背包都不越出窗口。

use mw_items::PlayerInv;
use mw_ui::{effective_scale, Button, Data, DrawCmd, DrawList, Key, Settings, Ui, UiEvent};
mod common;
use common::*;

const WINDOWS: [(f32, f32); 6] = [
    (640.0, 480.0),
    (800.0, 600.0),
    (854.0, 480.0),
    (1280.0, 720.0),
    (1280.0, 1000.0),
    (1920.0, 1080.0),
];
const SETTINGS: [f32; 4] = [0.0, 1.0, 2.0, 3.0];

fn center(list: &DrawList, label: &str) -> Option<(f32, f32)> {
    list.cmds.iter().find_map(|c| match c {
        DrawCmd::Text { x, y, text, .. } if text == label => Some((*x, *y)),
        _ => None,
    })
}

/// 断言所有绘制命令都在 `size` 之内（容许半个点的取整误差）。
fn assert_inside(list: &DrawList, size: (f32, f32), what: &str) {
    let eps = 0.5;
    for c in &list.cmds {
        match c {
            DrawCmd::Fill { rect, .. }
            | DrawCmd::Frame { rect, .. }
            | DrawCmd::Item { rect, .. } => assert!(
                rect.x >= -eps
                    && rect.y >= -eps
                    && rect.right() <= size.0 + eps
                    && rect.bottom() <= size.1 + eps,
                "{what}: {rect:?} 超出 {size:?}"
            ),
            DrawCmd::Text {
                x,
                y,
                size: s,
                text,
                ..
            } => assert!(
                *x >= -eps && *y >= -eps && *x <= size.0 + eps && y + s <= size.1 + eps,
                "{what}: 文字 {text:?} 在 ({x}, {y}) 超出 {size:?}"
            ),
        }
    }
}

struct Rig<'a> {
    ui: Ui,
    p: PlayerInv,
    d: Data<'a>,
    size: (f32, f32),
    what: String,
}

impl Rig<'_> {
    fn draw(&self) -> DrawList {
        let mut list = DrawList::default();
        self.ui.draw(&self.d, &self.p, None, &mut list);
        assert_inside(&list, self.size, &self.what);
        list
    }

    fn click_text(&mut self, label: &str) {
        let list = self.draw();
        let (x, y) = center(&list, label).unwrap_or_else(|| panic!("{}: 缺少 {label}", self.what));
        let ev = |ui: &mut Ui, p: &mut PlayerInv, d: &Data, e: UiEvent| ui.event(&e, d, p, None);
        ev(
            &mut self.ui,
            &mut self.p,
            &self.d,
            UiEvent::Move { x, y: y + 8.0 },
        );
        ev(
            &mut self.ui,
            &mut self.p,
            &self.d,
            UiEvent::Press {
                button: Button::Left,
                shift: false,
            },
        );
        ev(
            &mut self.ui,
            &mut self.p,
            &self.d,
            UiEvent::Release {
                button: Button::Left,
            },
        );
    }

    fn key(&mut self, k: Key) {
        self.ui.event(&UiEvent::Key(k), &self.d, &mut self.p, None);
    }
}

#[test]
fn menus_settings_keys_and_inventory_stay_inside_every_window() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    for window in WINDOWS {
        for setting in SETTINGS {
            let scale = effective_scale(setting, window);
            let size = (window.0 / scale, window.1 / scale);
            let what = format!("窗口 {window:?} 缩放设置 {setting} → {scale}");
            let settings = Settings {
                gui_scale: setting,
                ..Settings::default()
            };
            let mut r = Rig {
                ui: Ui::new(size, settings),
                p: PlayerInv::new(),
                d,
                size,
                what,
            };
            // 背包。
            r.key(Key::Inventory);
            r.draw();
            r.key(Key::Inventory);
            // 暂停菜单 → 设置各页 → 按键页。
            r.key(Key::Escape);
            r.draw();
            r.click_text("设置");
            for tab in ["画面", "操作", "可达性", "声音", "界面", "开发者"] {
                r.click_text(tab);
                r.draw();
            }
            r.click_text("操作");
            r.click_text("手柄按键…");
            r.draw();
            r.click_text("切换到：界面与功能");
            r.draw();
            r.click_text("返回");
            r.click_text("按键设置…");
            for _ in 0..4 {
                let list = r.draw();
                let next = list
                    .texts()
                    .find(|t| t.starts_with("切换到："))
                    .map(str::to_owned);
                match next {
                    Some(label) => r.click_text(&label),
                    None => break,
                }
            }
        }
    }
}

#[test]
fn auto_scale_picks_the_largest_integer_that_fits_and_manual_values_step_down() {
    let (cw, ch) = mw_ui::content_min();
    for window in WINDOWS {
        let auto = effective_scale(0.0, window);
        assert!(auto >= 0.5);
        if auto >= 1.0 {
            assert_eq!(auto.fract(), 0.0, "自动档取整数倍：{window:?}");
            assert!(cw * auto <= window.0 && ch * auto <= window.1, "{window:?}");
            if auto < 4.0 {
                let up = auto + 1.0;
                assert!(
                    cw * up > window.0 || ch * up > window.1,
                    "还能再放大 {window:?}"
                );
            }
        }
        // 手动值不会比放得下的更大，也不会比自动档更小地超出。
        for setting in [1.0, 2.0, 3.0] {
            let s = effective_scale(setting, window);
            assert!(s <= setting && s >= 0.5);
            if s > 0.5 {
                assert!(ch * s <= window.1 + 0.01 && cw * s <= window.0 + 0.01);
            }
        }
    }
    // 大窗口里手动值原样保留。
    assert_eq!(effective_scale(2.0, (1920.0, 1080.0)), 2.0);
}

#[test]
fn a_page_that_does_not_fit_scrolls_and_keeps_title_and_done_fixed() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let size = (420.0, 260.0);
    let mut r = Rig {
        ui: Ui::new(size, Settings::default()),
        p: PlayerInv::new(),
        d,
        size,
        what: "窄矮窗口".into(),
    };
    r.key(Key::Escape);
    r.click_text("设置");
    let before = r.draw();
    assert!(center(&before, "视距").is_some());
    assert!(center(&before, "完成").is_some() && center(&before, "设置").is_some());
    let last = "显示帧率";
    assert!(
        center(&before, last).is_none(),
        "单列放不下，最后一项在视口外"
    );
    // 滚到底，多滚无妨。
    for _ in 0..12 {
        r.ui.event(&UiEvent::Scroll(1), &r.d, &mut r.p, None);
    }
    let after = r.draw();
    assert!(center(&after, last).is_some(), "滚动后看得到最后一项");
    assert!(center(&after, "视距").is_none());
    assert!(center(&after, "完成").is_some() && center(&after, "设置").is_some());
}
