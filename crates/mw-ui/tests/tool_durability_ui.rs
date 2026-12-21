//! 工具耐久条与本地化提示行的界面测试。

use mw_items::{Cursor, ItemStack, PlayerInv};
use mw_sandbox::builtin;
use mw_ui::draw::Color;
use mw_ui::i18n::{self, LangTable, Locale, Localizer};
use mw_ui::slot_view::draw_slots;
use mw_ui::slots::{Region, SlotPanel, Target};
use mw_ui::{hud, theme, tips, Data, DrawCmd, DrawList, Rect};

fn has_durability_bar_fill(out: &DrawList, color: Color) -> bool {
    out.cmds.iter().any(|cmd| match cmd {
        DrawCmd::Fill { rect, color: c } => (rect.h - 3.0).abs() < 0.01 && *c == color,
        _ => false,
    })
}

fn has_durability_bar_bg(out: &DrawList) -> bool {
    out.cmds.iter().any(|cmd| match cmd {
        DrawCmd::Fill { rect, color } => (rect.h - 3.0).abs() < 0.01 && *color == theme::PANEL_EDGE,
        _ => false,
    })
}

fn localizer_for(code: &str) -> Localizer {
    let zh = Locale::parse("zh_cn").unwrap();
    let en = Locale::parse("en_us").unwrap();
    let active = Locale::parse(code).unwrap();
    let mut loc = Localizer::new(active, zh.clone());
    loc.load_layer(&zh, &LangTable::from_text(i18n::BUILTIN_ZH_CN).unwrap());
    loc.load_layer(&en, &LangTable::from_text(i18n::BUILTIN_EN_US).unwrap());
    loc
}

#[test]
fn hotbar_and_inventory_show_bar_only_when_damaged() {
    let (items, recipes) = builtin().unwrap();
    let data = Data {
        items: &items,
        recipes: &recipes,
    };
    let pick = items.id("wooden_pick").unwrap();
    let max = items.get(pick).tool.unwrap().max_durability;
    let fresh = ItemStack::new(pick, 1);
    let good = items.damage_tool(fresh, max / 4).unwrap();
    let mid = items.damage_tool(fresh, max * 3 / 5).unwrap();
    let low = items.damage_tool(fresh, max - 1).unwrap();

    // 满耐久工具不画耐久条。
    let mut player = PlayerInv::new();
    player.sync(&items);
    player.inv.set(0, Some(fresh));
    let mut out = DrawList::default();
    hud::draw(&data, &player, (800.0, 600.0), true, &mut out);
    assert!(!has_durability_bar_bg(&out));

    // 受损工具在快捷栏中按剩余比例着三档颜色。
    for (stack, expected) in [
        (good, theme::GOOD),
        (mid, theme::ENERGY),
        (low, theme::WARN),
    ] {
        player.inv.set(0, Some(stack));
        let mut out = DrawList::default();
        hud::draw(&data, &player, (800.0, 600.0), true, &mut out);
        assert!(has_durability_bar_bg(&out));
        assert!(has_durability_bar_fill(&out, expected));
    }

    // 背包/容器面板（draw_slots）同样绘制耐久条。
    let mut panel = SlotPanel::default();
    panel.slots.push((
        Rect::new(10.0, 10.0, 36.0, 36.0),
        Target {
            region: Region::Player,
            index: 0,
        },
    ));
    let mut out = DrawList::default();
    draw_slots(&mut out, &items, &panel, &|_| Some(low), &|_| false);
    assert!(has_durability_bar_bg(&out));
    assert!(has_durability_bar_fill(&out, theme::WARN));

    // 指针上抓着的受损工具也绘制耐久条。
    let mut out = DrawList::default();
    mw_ui::slot_view::draw_pointer(
        &mut out,
        &items,
        &panel,
        Cursor(Some(low)),
        &|_| None,
        (800.0, 600.0),
    );
    assert!(has_durability_bar_bg(&out));
    assert!(has_durability_bar_fill(&out, theme::WARN));
}

#[test]
fn stack_lines_localize_durability_in_zh_cn_and_en_us() {
    let (items, _) = builtin().unwrap();
    let pick = items.id("wooden_pick").unwrap();
    let max = items.get(pick).tool.unwrap().max_durability;
    let worn = items.damage_tool(ItemStack::new(pick, 1), 7).unwrap();
    let cur = max - 7;

    tips::set_advanced(false);
    let zh_lines = i18n::with_override(localizer_for("zh_cn"), || tips::stack_lines(&items, worn));
    assert_eq!(
        zh_lines.last().map(String::as_str),
        Some(format!("耐久：{cur}/{max}").as_str())
    );

    let en_lines = i18n::with_override(localizer_for("en_us"), || tips::stack_lines(&items, worn));
    assert_eq!(
        en_lines.last().map(String::as_str),
        Some(format!("Durability: {cur}/{max}").as_str())
    );
}
