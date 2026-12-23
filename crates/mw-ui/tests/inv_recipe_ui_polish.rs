//! 背包、创造、配方窗口、查询栏与准星信息卡的四种外观视觉回归测试。

use mw_items::{Category, PlayerInv};
use mw_ui::creative_screen::CreativeScreen;
use mw_ui::draw::Color;
use mw_ui::inventory_screen::InventoryScreen;
use mw_ui::look_card::{card_rect, draw as draw_look_card, LookCard};
use mw_ui::settings::{UiBrightness, UiStyle};
use mw_ui::skin::Look;
use mw_ui::theme::{ACCENT, TIP_BG};
use mw_ui::{Data, DrawCmd, DrawList, Key, Settings, Ui, UiEvent};

mod common;
use common::*;

const ALL_LOOKS: [Look; 4] = [Look::Raw, Look::Classic, Look::Light, Look::Dark];
const WIDE: (f32, f32) = (1100.0, 540.0);

fn forbidden_colors() -> [Color; 5] {
    [
        Color::rgb(0x5a6bc0),
        Color::rgb(0x8ea2ff),
        Color::rgb(0x3a4a8c),
        Color(179, 48, 44, 90),
        Color(255, 255, 255, 60),
    ]
}

fn forbidden_search_colors() -> [Color; 3] {
    [
        Color::rgb(0x0b0e11),
        Color::rgb(0xf4f5f7),
        Color::rgb(0x8b8f99),
    ]
}

fn has_color(list: &DrawList, target: Color) -> bool {
    list.cmds.iter().any(|c| match c {
        DrawCmd::Fill { color, .. } | DrawCmd::Frame { color, .. } => *color == target,
        _ => false,
    })
}

fn has_color_in(list: &DrawList, rect: mw_ui::Rect, target: Color) -> bool {
    list.cmds.iter().any(|c| match c {
        DrawCmd::Fill { rect: r, color } | DrawCmd::Frame { rect: r, color, .. } => {
            *color == target
                && r.x >= rect.x - 1.0
                && r.right() <= rect.right() + 1.0
                && r.y >= rect.y - 1.0
                && r.bottom() <= rect.bottom() + 1.0
        }
        _ => false,
    })
}

fn settings_for(look: Look) -> Settings {
    let mut s = Settings::default();
    match look {
        Look::Raw | Look::Classic => s.appearance.style = UiStyle::Classic,
        Look::Light => {
            s.appearance.style = UiStyle::Modern;
            s.appearance.brightness = UiBrightness::Light;
        }
        Look::Dark => {
            s.appearance.style = UiStyle::Modern;
            s.appearance.brightness = UiBrightness::Dark;
        }
    }
    s
}

#[test]
fn inventory_figure_avoids_pure_black_and_ghost_matches_slot_brightness() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let p = PlayerInv::new();
    let inv = InventoryScreen::new(SIZE, 2);

    for look in ALL_LOOKS {
        let mut out = DrawList::default();
        if look == Look::Raw {
            inv.draw(&d, &p, &mut out);
        } else {
            let mut ui = Ui::new(SIZE, settings_for(look));
            ui.open_inventory(false);
            ui.draw_screen(&d, &p, None, &mut out);
        }
        assert!(
            !has_color(&out, Color::rgb(0x000000)),
            "{look:?} 人物框不应出现纯黑 #000000"
        );
        let dark_ghost = Color(255, 255, 255, 64);
        let light_ghost = Color(0, 0, 0, 70);
        match look {
            Look::Raw | Look::Dark => {
                assert!(
                    has_color(&out, dark_ghost),
                    "{look:?} 深色槽上空装备剪影应为浅色"
                );
            }
            Look::Classic | Look::Light => {
                assert!(
                    has_color(&out, light_ghost),
                    "{look:?} 浅色槽上空装备剪影应为深色"
                );
            }
        }
    }
}

#[test]
fn creative_tabs_distinguish_active_hover_and_normal_across_looks() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let mut p = PlayerInv::new();
    let mut s = CreativeScreen::with_tabs(
        SIZE,
        &w.items,
        &[
            ("ui.creative.tab.all".into(), None),
            ("ui.creative.tab.device".into(), Some(Category::Device)),
            ("ui.creative.tab.bag".into(), None),
        ],
    );
    let t0 = s.tab_rect(0);
    let t1 = s.tab_rect(1);
    let cmds_for = |list: &DrawList, rect: mw_ui::Rect| -> Vec<DrawCmd> {
        list.cmds
            .iter()
            .filter(|c| match c {
                DrawCmd::Fill { rect: r, .. } | DrawCmd::Frame { rect: r, .. } => {
                    r.x >= rect.x
                        && r.right() <= rect.right()
                        && r.y >= rect.y
                        && r.bottom() <= rect.bottom()
                }
                _ => false,
            })
            .cloned()
            .collect()
    };

    for look in ALL_LOOKS {
        let mut out = DrawList::default();
        if look == Look::Raw {
            s.event(
                &UiEvent::Move {
                    x: t1.x + 2.0,
                    y: t1.y + 2.0,
                },
                &d,
                &mut p,
            );
            s.draw(&d, &p, &mut out);
        } else {
            let mut ui = Ui::new(SIZE, settings_for(look));
            ui.set_creative(true);
            ui.register_creative_tab(1, "ui.creative.tab.device", Category::Device);
            ui.event(&UiEvent::Key(Key::Inventory), &d, &mut p, None);
            ui.event(
                &UiEvent::Move {
                    x: t1.x + 2.0,
                    y: t1.y + 2.0,
                },
                &d,
                &mut p,
                None,
            );
            ui.draw_screen(&d, &p, None, &mut out);
        }
        assert_ne!(
            cmds_for(&out, t0),
            cmds_for(&out, t1),
            "{look:?} 创造模式选中页签与悬停页签应有明显区分"
        );
    }
}

#[test]
fn dock_and_recipe_window_drop_hardcoded_clashing_colors_across_looks() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let gear = w.items.id("gear").unwrap();
    let p = PlayerInv::new();

    for look in ALL_LOOKS {
        let mut ui = Ui::new(WIDE, settings_for(look));
        ui.enable_recipes();
        ui.open_inventory(true);
        ui.dock_mut()
            .show(gear, mw_ui::lookup_dock::DockMode::HowToMake);
        let dock = ui.dock_rect().unwrap();
        ui.event(
            &UiEvent::Move {
                x: dock.x + 8.0,
                y: dock.y + 8.0,
            },
            &d,
            &mut PlayerInv::new(),
            None,
        );
        let mut out = DrawList::default();
        ui.draw_screen(&d, &p, None, &mut out);
        for bad in forbidden_colors() {
            assert!(
                !has_color(&out, bad),
                "{look:?} 查询栏/配方窗口仍包含失配硬编码颜色 {bad:?}"
            );
        }
        let search_box = mw_ui::Rect::new(dock.x + 28.0, dock.bottom() - 24.0, dock.w - 56.0, 24.0);
        for bad in forbidden_search_colors() {
            assert!(
                !has_color_in(&out, search_box, bad),
                "{look:?} 查询栏搜索框仍包含硬编码颜色 {bad:?}"
            );
        }
    }
}

#[test]
fn look_card_clamps_long_id_and_follows_look_palette() {
    let w = world();
    let card = LookCard {
        icon: w.items.id("gear"),
        lines: vec![
            "非常长的方块名称示例用于窄屏测试".into(),
            "base:very_long_identifier_for_narrow_viewport_clamping_check".into(),
        ],
    };
    let narrow = (260.0, 180.0);
    let r = card_rect(&card, narrow);
    assert!(r.x >= 0.0 && r.right() <= narrow.0, "窄屏信息卡越界: {r:?}");

    let mut raw = DrawList::default();
    draw_look_card(&card, &w.items, narrow, &mut raw);
    assert!(has_color(&raw, TIP_BG));
    assert!(has_color(&raw, ACCENT));

    let mut ui = Ui::new(narrow, settings_for(Look::Light));
    ui.set_look(Some(card));
    let mut light = DrawList::default();
    ui.draw(
        &Data {
            items: &w.items,
            recipes: &w.recipes,
        },
        &PlayerInv::new(),
        None,
        &mut light,
    );
    assert!(has_color(&light, TIP_BG), "HUD 准星信息卡默认保持深色衬底");
}
