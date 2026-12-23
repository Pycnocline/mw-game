use mw_items::{ItemRegistry, PlayerInv};
use mw_ui::vault_screen::COLS;
use mw_ui::{
    Button, DrawList, Key, Rect, UiAction, UiEvent, VaultRow, VaultScreen, VaultSort, VaultTab,
};

fn rows() -> Vec<VaultRow> {
    let row = |key, fluid, name: &str, count| VaultRow {
        key,
        fluid,
        name: name.into(),
        count,
        craftable: false,
    };
    vec![
        row(1, false, "铁锭", 500),
        row(2, false, "铜锭", 30),
        row(7, true, "熔融铁", 4_000),
    ]
}

fn screen() -> VaultScreen {
    VaultScreen::new((800.0, 600.0), rows(), PlayerInv::new().inv.len())
}

fn ev(s: &mut VaultScreen, e: UiEvent) -> Vec<UiAction> {
    s.event(&e, &ItemRegistry::default(), &mut PlayerInv::new())
}

fn click_at(s: &mut VaultScreen, r: Rect, button: Button, shift: bool) -> Vec<UiAction> {
    ev(
        s,
        UiEvent::Move {
            x: r.x + r.w / 2.0,
            y: r.y + r.h / 2.0,
        },
    );
    ev(s, UiEvent::Press { button, shift })
}

fn take(fluid: bool, key: u32, amount: u64) -> Vec<UiAction> {
    vec![UiAction::VaultTake { fluid, key, amount }]
}

#[test]
fn clicking_a_cell_takes_a_stack_and_never_more_than_exists() {
    let mut s = screen();
    let c = |s: &VaultScreen, i| s.cell_rect(i);
    let r0 = c(&s, 0);
    assert_eq!(
        click_at(&mut s, r0, Button::Left, false),
        take(false, 1, 64)
    );
    assert_eq!(
        click_at(&mut s, r0, Button::Right, false),
        take(false, 1, 32)
    );
    assert_eq!(
        click_at(&mut s, r0, Button::Left, true),
        take(false, 1, 500)
    );
    let r1 = c(&s, 1);
    assert_eq!(
        click_at(&mut s, r1, Button::Left, false),
        take(false, 2, 30)
    );
    let r2 = c(&s, 2);
    assert_eq!(
        click_at(&mut s, r2, Button::Left, false),
        take(true, 7, 1_000)
    );
    let r3 = c(&s, 3);
    assert!(
        click_at(&mut s, r3, Button::Left, false).is_empty(),
        "an empty cell does nothing"
    );
}

#[test]
fn typing_and_side_buttons_report_the_new_query() {
    let mut s = screen();
    match &ev(&mut s, UiEvent::Char('铁'))[..] {
        [UiAction::VaultQuery(q)] => assert_eq!(q.search, "铁"),
        other => panic!("{other:?}"),
    }
    assert!(!ev(&mut s, UiEvent::Key(Key::Backspace)).is_empty());
    assert!(
        ev(&mut s, UiEvent::Key(Key::Backspace)).is_empty(),
        "nothing left to delete"
    );
    let (tab, sort, dir) = (s.side_rect(0), s.side_rect(1), s.side_rect(2));
    click_at(&mut s, tab, Button::Left, false);
    assert_eq!(s.query.tab, VaultTab::Items);
    click_at(&mut s, tab, Button::Left, false);
    assert_eq!(s.query.tab, VaultTab::Fluids);
    click_at(&mut s, tab, Button::Left, false);
    assert_eq!(s.query.tab, VaultTab::Both);
    click_at(&mut s, sort, Button::Left, false);
    assert_eq!(s.query.sort, VaultSort::Count);
    assert!(!s.query.descending);
    let a = click_at(&mut s, dir, Button::Left, false);
    assert!(s.query.descending);
    assert!(matches!(a[..], [UiAction::VaultQuery(_)]));
}

#[test]
fn escape_and_scrolling_by_rows() {
    let mut s = screen();
    assert_eq!(
        ev(&mut s, UiEvent::Key(Key::Escape)),
        vec![UiAction::Closed]
    );
    let many: Vec<_> = (0..100u32)
        .map(|k| VaultRow {
            key: k,
            fluid: false,
            name: format!("物{k}"),
            count: 5,
            craftable: false,
        })
        .collect();
    s.set_rows(many);
    let top = |s: &mut VaultScreen| match &{
        let r = s.cell_rect(0);
        click_at(s, r, Button::Left, false)
    }[..]
    {
        [UiAction::VaultTake { key, .. }] => *key,
        other => panic!("{other:?}"),
    };
    assert_eq!(top(&mut s), 0);
    ev(&mut s, UiEvent::Scroll(2));
    assert_eq!(top(&mut s), 2 * COLS as u32);
    ev(&mut s, UiEvent::Scroll(-1));
    assert_eq!(top(&mut s), COLS as u32);
    // 100 条共 12 行，可见 5 行，最大偏移 7 行。
    ev(&mut s, UiEvent::Scroll(i32::MAX));
    assert_eq!(top(&mut s), 7 * COLS as u32);
    ev(&mut s, UiEvent::Scroll(i32::MIN));
    assert_eq!(top(&mut s), 0);
    ev(&mut s, UiEvent::Scroll(100));
    s.set_rows(rows());
    assert_eq!(top(&mut s), 1);
}

#[test]
fn drawing_emits_icons_counts_and_a_hover_tip() {
    let mut s = screen();
    let items = ItemRegistry::default();
    let mut out = DrawList::default();
    s.draw(&items, &PlayerInv::new(), &mut out);
    assert!(
        out.texts().any(|t| t == "500"),
        "short stack counts are drawn"
    );
    assert!(out.texts().any(|t| t == "4B"), "fluids show in buckets");
    let at = s.cell_rect(0);
    ev(
        &mut s,
        UiEvent::Move {
            x: at.x + 5.0,
            y: at.y + 5.0,
        },
    );
    let mut hover = DrawList::default();
    s.draw(&items, &PlayerInv::new(), &mut hover);
    assert!(
        hover.texts().any(|t| t == "铁锭"),
        "the hover tip names the item"
    );
}

fn press_at(s: &mut VaultScreen, r: Rect, button: Button, shift: bool) -> Vec<UiAction> {
    click_at(s, r, button, shift)
}

#[test]
fn crafting_grid_places_clears_and_crafts_only_when_ready() {
    use mw_ui::VaultPreview;
    let mut s = screen();
    // 没选物品时点合成格什么也不做。
    let c0 = s.craft_cell_rect(0);
    assert!(press_at(&mut s, c0, Button::Left, false).is_empty());
    // 中键选铁锭（第 0 格），左键放进合成格 0 和 4。
    let n0 = s.cell_rect(0);
    assert!(press_at(&mut s, n0, Button::Middle, false).is_empty());
    assert_eq!(s.ghost(), Some(1));
    let a = press_at(&mut s, c0, Button::Left, false);
    assert_eq!(a, vec![UiAction::VaultPattern(s.pattern())]);
    let c4 = s.craft_cell_rect(4);
    press_at(&mut s, c4, Button::Left, false);
    assert_eq!(s.pattern()[0], Some(1));
    assert_eq!(s.pattern()[4], Some(1));
    // 重复放同一物品不产生动作。
    assert!(press_at(&mut s, c4, Button::Left, false).is_empty());
    // 流体不能选。
    let fluid = s.cell_rect(2);
    press_at(&mut s, fluid, Button::Middle, false);
    assert_eq!(s.ghost(), Some(1));
    // 预览没给或材料不足时点成品无效；够了才制作。
    let res = s.result_rect();
    assert!(press_at(&mut s, res, Button::Left, false).is_empty());
    s.set_preview(Some(VaultPreview {
        item: 9,
        count: 2,
        ready: false,
    }));
    assert!(press_at(&mut s, res, Button::Left, false).is_empty());
    s.set_preview(Some(VaultPreview {
        item: 9,
        count: 2,
        ready: true,
    }));
    let pattern = s.pattern();
    assert_eq!(
        press_at(&mut s, res, Button::Left, true),
        vec![UiAction::VaultCraft { pattern, all: true }]
    );
    // 右键清格会作废预览；清空按钮清全部。
    let a = press_at(&mut s, c0, Button::Right, false);
    assert!(matches!(a[..], [UiAction::VaultPattern(_)]));
    assert_eq!(s.pattern()[0], None);
    let clear = s.clear_rect();
    press_at(&mut s, clear, Button::Left, false);
    assert_eq!(s.pattern(), [None; 9]);
    assert_eq!(s.ghost(), None);
}
