use mw_items::{Category, PlayerInv};
use mw_ui::{Button, Data, Screen, Settings, Ui, UiEvent};
mod common;
use common::*;

fn open(w: &World) -> (Ui, PlayerInv) {
    let mut ui = Ui::new(SIZE, Settings::default());
    ui.set_creative(true);
    let mut p = PlayerInv::new();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    ui.event(&UiEvent::Key(mw_ui::Key::Inventory), &d, &mut p, None);
    (ui, p)
}

fn screen(ui: &mut Ui) -> &mut mw_ui::creative_screen::CreativeScreen {
    let Screen::Creative(s) = &mut ui.screen else {
        panic!("没有打开创造物品栏")
    };
    s
}

#[test]
fn e_opens_the_creative_inventory_listing_every_item() {
    let w = world();
    let (mut ui, _) = open(&w);
    assert_eq!(screen(&mut ui).shown().len(), w.items.ids().count());
}

#[test]
fn tabs_filter_by_category_and_search_narrows() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let mut ui = Ui::new(SIZE, Settings::default());
    ui.set_creative(true);
    ui.register_creative_tab(2, "ui.creative.tab.device", Category::Device);
    let mut p = PlayerInv::new();
    ui.event(&UiEvent::Key(mw_ui::Key::Inventory), &d, &mut p, None);
    let tab = screen(&mut ui).tab_rect(2);
    goto(&mut ui, &d, &mut p, tab);
    press(&mut ui, &d, &mut p, Button::Left, false);
    let shown = screen(&mut ui).shown().to_vec();
    assert!(!shown.is_empty());
    assert!(shown
        .iter()
        .all(|&i| w.items.get(i).category == Category::Device));
    let search = screen(&mut ui).search_box();
    goto(&mut ui, &d, &mut p, search);
    press(&mut ui, &d, &mut p, Button::Left, false);
    for c in "熔炉".chars() {
        ui.event(&UiEvent::Char(c), &d, &mut p, None);
    }
    let names: Vec<_> = screen(&mut ui)
        .shown()
        .iter()
        .map(|&i| w.items.get(i).name.clone())
        .collect();
    assert_eq!(names, vec!["熔炉".to_string()]);
}

#[test]
fn clicking_takes_a_full_stack_and_the_hotbar_and_trash_work() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let (mut ui, mut p) = open(&w);
    let first = screen(&mut ui).shown()[0];
    let cell = screen(&mut ui).result_cell(0).unwrap();
    goto(&mut ui, &d, &mut p, cell);
    press(&mut ui, &d, &mut p, Button::Left, false);
    assert_eq!(
        p.cursor.0.map(|c| (c.item, c.count)),
        Some((first, w.items.max_stack(first)))
    );
    let hot = screen(&mut ui).hotbar_cell(4);
    goto(&mut ui, &d, &mut p, hot);
    press(&mut ui, &d, &mut p, Button::Left, false);
    assert_eq!(p.inv.get(4).map(|s| s.item), Some(first));
    assert!(p.cursor.0.is_none(), "放下后光标空了");
    // 中键取满，再点垃圾格删掉。
    goto(&mut ui, &d, &mut p, cell);
    press(&mut ui, &d, &mut p, Button::Middle, false);
    assert!(p.cursor.0.is_some());
    let trash = screen(&mut ui).trash_cell();
    goto(&mut ui, &d, &mut p, trash);
    press(&mut ui, &d, &mut p, Button::Left, false);
    assert!(p.cursor.0.is_none());
    // Shift+左键直接进背包。
    goto(&mut ui, &d, &mut p, cell);
    press(&mut ui, &d, &mut p, Button::Left, true);
    assert!(p.inv.count(first) > w.items.max_stack(first));
}

#[test]
fn palette_clicks_are_recorded_for_the_action_layer() {
    use mw_ui::slot_ops::{
        KIND_CLICK, KIND_PALETTE, PALETTE_FILL, PALETTE_GIVE, PALETTE_LEFT, PALETTE_RIGHT,
        PALETTE_TRASH,
    };
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let (mut ui, mut p) = open(&w);
    let first = screen(&mut ui).shown()[0];
    let cell = screen(&mut ui).result_cell(0).unwrap();
    let trash = screen(&mut ui).trash_cell();
    let hot = screen(&mut ui).hotbar_cell(4);
    for (at, button, shift) in [
        (cell, Button::Left, false),
        (cell, Button::Right, false),
        (cell, Button::Middle, false),
        (cell, Button::Left, true),
        (trash, Button::Left, false),
        (hot, Button::Right, false),
    ] {
        goto(&mut ui, &d, &mut p, at);
        press(&mut ui, &d, &mut p, button, shift);
    }
    let ops = ui.take_slot_ops();
    let got: Vec<_> = ops.iter().map(|o| (o.kind, o.button)).collect();
    assert_eq!(
        got,
        [
            (KIND_PALETTE, PALETTE_LEFT),
            (KIND_PALETTE, PALETTE_RIGHT),
            (KIND_PALETTE, PALETTE_FILL),
            (KIND_PALETTE, PALETTE_GIVE),
            (KIND_PALETTE, PALETTE_TRASH),
            (KIND_CLICK, 1),
        ]
    );
    let id = u32::from(ops[0].slot) | (u32::from(ops[0].slot2) << 16);
    assert_eq!(id, first.0, "物品表序号拆成低、高 16 位");
    assert!(ui.take_slot_ops().is_empty(), "取走后清空");
}

#[test]
fn the_bag_tab_shows_the_normal_inventory_and_escape_closes() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let (mut ui, mut p) = open(&w);
    assert!(
        !screen(&mut ui).tab_names().contains(&"机器"),
        "基础沙盒默认不显示机器标签页"
    );
    let last = screen(&mut ui).tab_names().len() - 1;
    let tab = screen(&mut ui).tab_rect(last);
    goto(&mut ui, &d, &mut p, tab);
    press(&mut ui, &d, &mut p, Button::Left, false);
    let mut list = mw_ui::DrawList::default();
    ui.draw(&d, &p, None, &mut list);
    let texts: Vec<&str> = list.texts().collect();
    assert!(
        texts.contains(&"背带与增容核") && texts.contains(&"背包"),
        "{texts:?}"
    );
    let acts = ui.event(&UiEvent::Key(mw_ui::Key::Escape), &d, &mut p, None);
    assert_eq!(acts, vec![mw_ui::UiAction::Closed]);
    assert!(!ui.wants_pointer());
}

#[test]
fn the_trash_does_not_cover_the_hotbar_and_the_scrollbar_drags() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let (mut ui, mut p) = open(&w);
    let s = screen(&mut ui);
    let (trash, last) = (s.trash_cell(), s.hotbar_cell(8));
    assert!(last.right() <= trash.x, "垃圾格压住了快捷栏最后一格");
    let first_before = s.result_cell(0).is_some();
    assert!(first_before);
    // 物品够多时拖动滚动条到底：结果网格往下滚了。
    let bar = s.bar_rect();
    let shown = s.shown().len();
    assert!(shown > 36, "测试需要超过四行物品，现在 {shown}");
    ui.event(
        &UiEvent::Move {
            x: bar.x + bar.w / 2.0,
            y: bar.y + 2.0,
        },
        &d,
        &mut p,
        None,
    );
    press(&mut ui, &d, &mut p, Button::Left, false);
    ui.event(
        &UiEvent::Move {
            x: bar.x + bar.w / 2.0,
            y: bar.bottom() - 1.0,
        },
        &d,
        &mut p,
        None,
    );
    let at_bottom = screen(&mut ui).scrolled();
    assert!(at_bottom > 0, "拖到底应该滚下去");
    release(&mut ui, &d, &mut p, Button::Left);
    // 松开后再动鼠标不再拖动。
    ui.event(&UiEvent::Move { x: bar.x, y: bar.y }, &d, &mut p, None);
    assert_eq!(screen(&mut ui).scrolled(), at_bottom);
    // 滚轮也能滚回去。
    ui.event(&UiEvent::Scroll(-100), &d, &mut p, None);
    assert_eq!(screen(&mut ui).scrolled(), 0);
}

#[test]
fn the_search_box_needs_a_click_to_type_and_esc_steps_back() {
    use mw_ui::{Key, UiAction};
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let (mut ui, mut p) = open(&w);
    // 没点搜索框：不在输入，字母键留给快捷键。
    assert!(!screen(&mut ui).typing());
    let all = screen(&mut ui).shown().len();
    ui.event(&UiEvent::Char('煤'), &d, &mut p, None);
    assert!(screen(&mut ui).query.is_empty(), "没聚焦时文字不进搜索框");
    // 点一下搜索框才进入输入。
    let search = screen(&mut ui).search_box();
    goto(&mut ui, &d, &mut p, search);
    press(&mut ui, &d, &mut p, Button::Left, false);
    assert!(screen(&mut ui).typing());
    ui.event(&UiEvent::Char('煤'), &d, &mut p, None);
    assert_eq!(screen(&mut ui).query, "煤");
    assert!(screen(&mut ui).shown().len() < all);
    // Esc：先清空，再退出输入，最后才关闭界面。
    assert!(ui
        .event(&UiEvent::Key(Key::Escape), &d, &mut p, None)
        .is_empty());
    assert!(screen(&mut ui).query.is_empty() && screen(&mut ui).typing());
    assert!(ui
        .event(&UiEvent::Key(Key::Escape), &d, &mut p, None)
        .is_empty());
    assert!(!screen(&mut ui).typing());
    let a = ui.event(&UiEvent::Key(Key::Escape), &d, &mut p, None);
    assert!(a.contains(&UiAction::Closed));
}
