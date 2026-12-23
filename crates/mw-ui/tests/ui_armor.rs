//! 背包护甲槽布局、穿脱交互、槽位校验、提示文案与耐久条测试。

use mw_items::{ItemRegistry, ItemStack, PlayerInv, RecipeRegistry};
use mw_ui::slots::Region;
use mw_ui::{tips, widgets, Button, Data, DrawCmd, DrawList, Rect, Screen, Settings, Ui, UiEvent};

const SCREEN: (f32, f32) = (1280.0, 720.0);

fn armor_world() -> (ItemRegistry, RecipeRegistry) {
    let json = r#"{
        "items": [
            {"key": "fiber_helmet", "name": "纤维头盔", "category": "tool", "max_stack": 1, "color": 10058824,
             "armor": {"slot": "head", "defense": 1, "toughness": 0, "knockback_resistance_permille": 0, "max_durability": 60}},
            {"key": "heavy_iron_chestplate", "name": "重铁胸甲", "category": "tool", "max_stack": 1, "color": 8226966,
             "armor": {"slot": "chest", "defense": 8, "toughness": 2, "knockback_resistance_permille": 150, "max_durability": 520}},
            {"key": "strap", "name": "扩容背带", "category": "other", "max_stack": 1},
            {"key": "pouch", "name": "布袋", "category": "other", "max_stack": 1}
        ],
        "recipes": []
    }"#;
    let items = ItemRegistry::from_json(json).unwrap();
    let recipes = RecipeRegistry::from_json(&items, r#"{"recipes":[]}"#).unwrap();
    (items, recipes)
}

fn aim(ui: &mut Ui, d: &Data, p: &mut PlayerInv, region: Region, index: usize) {
    ui.event(&UiEvent::Move { x: 0.0, y: 0.0 }, d, p, None);
    let Screen::Inventory(s) = &ui.screen else {
        panic!("inventory expected")
    };
    let (r, _) = *s
        .panel
        .slots
        .iter()
        .find(|(_, t)| t.region == region && t.index == index)
        .expect("slot missing");
    ui.event(
        &UiEvent::Move {
            x: r.x + 4.0,
            y: r.y + 4.0,
        },
        d,
        p,
        None,
    );
}

fn click(ui: &mut Ui, d: &Data, p: &mut PlayerInv, region: Region, index: usize, shift: bool) {
    aim(ui, d, p, region, index);
    ui.event(
        &UiEvent::Press {
            button: Button::Left,
            shift,
        },
        d,
        p,
        None,
    );
    ui.event(
        &UiEvent::Release {
            button: Button::Left,
        },
        d,
        p,
        None,
    );
}

#[test]
fn personal_inventory_armor_slots_never_overlap_with_or_without_pack() {
    let (items, recipes) = armor_world();
    let d = Data {
        items: &items,
        recipes: &recipes,
    };
    let pouch = items.id("pouch").unwrap();
    for with_pack in [false, true] {
        let (mut ui, mut p) = (Ui::new(SCREEN, Settings::default()), PlayerInv::new());
        if with_pack {
            p.back.set(0, Some(ItemStack::new(pouch, 1)));
            p.sync(&items);
        }
        ui.open_inventory(false);
        ui.event(&UiEvent::Move { x: 0.0, y: 0.0 }, &d, &mut p, None);
        let Screen::Inventory(s) = &ui.screen else {
            panic!("inventory expected")
        };
        let armor_slots: Vec<_> = s
            .panel
            .slots
            .iter()
            .filter(|(_, t)| t.region == Region::Armor)
            .collect();
        assert_eq!(armor_slots.len(), 4);
        let rects: Vec<Rect> = s.panel.slots.iter().map(|(r, _)| *r).collect();
        for (i, a) in rects.iter().enumerate() {
            assert!(a.x >= 0.0 && a.y >= 0.0 && a.right() <= SCREEN.0 && a.bottom() <= SCREEN.1);
            for b in &rects[i + 1..] {
                let apart =
                    a.right() <= b.x || b.right() <= a.x || a.bottom() <= b.y || b.bottom() <= a.y;
                assert!(apart, "with_pack={with_pack}: 格子重叠 {a:?} {b:?}");
            }
        }
    }
}

#[test]
fn clicking_and_shift_clicking_equips_armor_and_rejects_mismatch() {
    let (items, recipes) = armor_world();
    let d = Data {
        items: &items,
        recipes: &recipes,
    };
    let helm = items.id("fiber_helmet").unwrap();
    let chest = items.id("heavy_iron_chestplate").unwrap();
    let (mut ui, mut p) = (Ui::new(SCREEN, Settings::default()), PlayerInv::new());
    p.inv.set(0, Some(ItemStack::new(helm, 1)));
    p.inv.set(1, Some(ItemStack::new(chest, 1)));
    ui.open_inventory(false);

    // 头盔放进胸甲槽应被拒绝。
    click(&mut ui, &d, &mut p, Region::Player, 0, false);
    click(&mut ui, &d, &mut p, Region::Armor, 1, false);
    assert!(p.armor.get(1).is_none());
    assert_eq!(p.cursor.0.unwrap().item, helm);

    // 放入头盔槽应成功。
    click(&mut ui, &d, &mut p, Region::Armor, 0, false);
    assert_eq!(p.armor.get(0).unwrap().item, helm);
    assert!(p.cursor.0.is_none());

    // Shift 点击胸甲自动穿戴，再次 Shift 点击卸回背包。
    click(&mut ui, &d, &mut p, Region::Player, 1, true);
    assert_eq!(p.armor.get(1).unwrap().item, chest);
    click(&mut ui, &d, &mut p, Region::Armor, 1, true);
    assert!(p.armor.get(1).is_none());
    assert_eq!(p.inv.count(chest), 1);
}

#[test]
fn armor_tooltips_and_durability_bar_show_stats_and_wear() {
    use mw_ui::i18n::{self, LangTable, Locale, Localizer};
    let zh = Locale::parse("zh_cn").unwrap();
    let mut loc = Localizer::new(zh.clone(), zh.clone());
    loc.load_layer(&zh, &LangTable::from_text(i18n::BUILTIN_ZH_CN).unwrap());

    let (items, _recipes) = armor_world();
    let helm = items.id("fiber_helmet").unwrap();
    let chest = items.id("heavy_iron_chestplate").unwrap();

    let (helm_lines, worn_chest, chest_lines) = i18n::with_override(loc, || {
        let helm_lines = tips::stack_lines(&items, ItemStack::new(helm, 1));
        let worn_chest = items.damage_armor(ItemStack::new(chest, 1), 120).unwrap();
        let chest_lines = tips::stack_lines(&items, worn_chest);
        (helm_lines, worn_chest, chest_lines)
    });
    assert!(helm_lines.iter().any(|l| l.contains("1")));
    assert!(!helm_lines.iter().any(|l| l.contains("韧性")));
    assert!(!helm_lines.iter().any(|l| l.contains("击退")));

    assert!(chest_lines.iter().any(|l| l.contains("8")));
    assert!(chest_lines.iter().any(|l| l.contains("2")));
    assert!(chest_lines.iter().any(|l| l.contains("15%")));
    assert!(chest_lines.iter().any(|l| l.contains("400/520")));

    let mut fresh_draw = DrawList::default();
    widgets::durability_bar(
        &mut fresh_draw,
        &items,
        Rect::new(0.0, 0.0, 36.0, 36.0),
        ItemStack::new(chest, 1),
    );
    assert!(fresh_draw.cmds.is_empty(), "满耐久不画耐久条");

    let mut worn_draw = DrawList::default();
    widgets::durability_bar(
        &mut worn_draw,
        &items,
        Rect::new(0.0, 0.0, 36.0, 36.0),
        worn_chest,
    );
    assert!(
        worn_draw
            .cmds
            .iter()
            .filter(|c| matches!(c, DrawCmd::Fill { .. }))
            .count()
            >= 2,
        "损耗护甲应画出底槽与进度两层矩形"
    );
}
