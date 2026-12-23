use mw_sandbox::builtin;
use mw_ui::settings::{Field, Settings};
use mw_ui::tips;

#[test]
fn the_standard_name_always_shows_and_advanced_tips_add_the_rest() {
    let (items, _) = builtin().unwrap();
    let id = items.id("dirt").unwrap();
    tips::set_advanced(false);
    assert_eq!(tips::item_lines(&items, id)[1..], ["base:dirt"]);
    tips::set_advanced(true);
    let lines = tips::item_lines(&items, id);
    assert_eq!(lines[1], "base:dirt");
    assert!(lines[2].starts_with("类别："));
    assert!(lines[3].starts_with("堆叠上限："));
    tips::set_advanced(false);
}

#[test]
fn the_look_panel_and_advanced_tips_are_toggles_in_the_settings() {
    let mut s = Settings::default();
    assert!(s.look_panel && !s.advanced_tips);
    assert!(Settings::is_toggle(Field::LookPanel) && Settings::is_toggle(Field::AdvancedTips));
    s.toggle(Field::LookPanel);
    s.toggle(Field::AdvancedTips);
    assert!(!s.look_panel && s.advanced_tips);
    let again = Settings::from_json(&s.to_json()).unwrap();
    assert_eq!(again, s);
    // 旧的设置文件没有这两项，读出来用默认值。
    let old = Settings::from_json(r#"{"fov": 80.0}"#).unwrap();
    assert!(old.look_panel && !old.advanced_tips);
}

#[test]
fn the_look_card_draws_icon_and_lines_only_while_no_screen_is_open() {
    use mw_items::{PlayerInv, RecipeRegistry};
    use mw_ui::{Data, DrawList, LookCard, Ui};
    let (items, recipes) = builtin().unwrap();
    let data = Data {
        items: &items,
        recipes: &recipes,
    };
    let _: &RecipeRegistry = data.recipes;
    let mut player = PlayerInv::new();
    player.sync(&items);
    let mut ui = Ui::new((800., 600.), Settings::default());
    ui.set_look(Some(LookCard {
        icon: items.id("furnace"),
        lines: vec!["熔炉".into(), "base:furnace · 来源 base".into()],
    }));
    let mut out = DrawList::default();
    ui.draw(&data, &player, None, &mut out);
    let texts: Vec<&str> = out.texts().collect();
    assert!(texts.contains(&"熔炉") && texts.contains(&"base:furnace · 来源 base"));
    ui.open_inventory(false);
    let mut out = DrawList::default();
    ui.draw(&data, &player, None, &mut out);
    assert!(
        !out.texts().any(|t| t == "base:furnace · 来源 base"),
        "开着界面时不画信息卡"
    );
}

#[test]
fn food_items_show_satiety_saturation_and_nutrition_groups() {
    let (items, _) = builtin().unwrap();
    let berry = items.id("berry").expect("berry food item");
    tips::set_advanced(false);
    let lines = tips::item_lines(&items, berry);
    assert!(
        lines
            .iter()
            .any(|l| l.contains("饱食 +") && l.contains("饱和 +")),
        "食物提示应含饱食与饱和: {lines:?}"
    );
    assert!(
        lines.iter().any(|l| l.starts_with("营养：")),
        "有营养分组的食物应显示营养行: {lines:?}"
    );
    let dirt = items.id("dirt").unwrap();
    let dirt_lines = tips::item_lines(&items, dirt);
    assert_eq!(
        dirt_lines.len(),
        2,
        "非食物不应追加饮食提示: {dirt_lines:?}"
    );
}
