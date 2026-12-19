use mw_ui::{Button, DrawList, Key, UiAction, UiEvent, VaultRow, VaultScreen, VaultSort, VaultTab};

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
    VaultScreen::new((800.0, 600.0), rows())
}

fn click(s: &mut VaultScreen, x: f32, y: f32, button: Button, shift: bool) -> Vec<UiAction> {
    s.event(&UiEvent::Move { x, y });
    s.event(&UiEvent::Press { button, shift })
}

const ROW0: (f32, f32) = (230.0, 210.0);

#[test]
fn clicking_a_row_takes_a_stack_and_never_more_than_exists() {
    let mut s = screen();
    let take = |fluid, key, amount| vec![UiAction::VaultTake { fluid, key, amount }];
    assert_eq!(
        click(&mut s, ROW0.0, ROW0.1, Button::Left, false),
        take(false, 1, 64)
    );
    assert_eq!(
        click(&mut s, ROW0.0, ROW0.1, Button::Right, false),
        take(false, 1, 32)
    );
    assert_eq!(
        click(&mut s, ROW0.0, ROW0.1, Button::Left, true),
        take(false, 1, 500)
    );
    let copper = (230.0, 230.0);
    assert_eq!(
        click(&mut s, copper.0, copper.1, Button::Left, false),
        take(false, 2, 30)
    );
    let fluid = (230.0, 250.0);
    assert_eq!(
        click(&mut s, fluid.0, fluid.1, Button::Left, false),
        take(true, 7, 1_000)
    );
    assert!(
        click(&mut s, 230.0, 290.0, Button::Left, false).is_empty(),
        "an empty row does nothing"
    );
}

#[test]
fn typing_and_buttons_report_the_new_query() {
    let mut s = screen();
    let a = s.event(&UiEvent::Char('铁'));
    match &a[..] {
        [UiAction::VaultQuery(q)] => assert_eq!(q.search, "铁"),
        other => panic!("{other:?}"),
    }
    assert!(!s.event(&UiEvent::Key(Key::Backspace)).is_empty());
    assert!(
        s.event(&UiEvent::Key(Key::Backspace)).is_empty(),
        "nothing left to delete"
    );
    click(&mut s, 430.0, 180.0, Button::Left, false);
    assert_eq!(s.query.tab, VaultTab::Items);
    click(&mut s, 520.0, 180.0, Button::Left, false);
    assert_eq!(s.query.sort, VaultSort::Count);
    click(&mut s, 520.0, 180.0, Button::Left, true);
    assert!(s.query.descending);
}

#[test]
fn put_button_escape_and_scrolling() {
    let mut s = screen();
    assert_eq!(
        click(&mut s, 230.0, 425.0, Button::Left, false),
        vec![UiAction::VaultPutHeld]
    );
    assert_eq!(s.event(&UiEvent::Key(Key::Escape)), vec![UiAction::Closed]);
    let many: Vec<_> = (0..25)
        .map(|k| VaultRow {
            key: k,
            fluid: false,
            name: format!("物{k}"),
            count: 5,
            craftable: false,
        })
        .collect();
    s.set_rows(many);
    s.event(&UiEvent::Scroll(3));
    let a = click(&mut s, ROW0.0, ROW0.1, Button::Left, false);
    assert_eq!(
        a,
        vec![UiAction::VaultTake {
            fluid: false,
            key: 3,
            amount: 5
        }]
    );
    s.event(&UiEvent::Scroll(-1));
    let a = click(&mut s, ROW0.0, ROW0.1, Button::Left, false);
    assert_eq!(
        a,
        vec![UiAction::VaultTake {
            fluid: false,
            key: 2,
            amount: 5
        }]
    );
    s.event(&UiEvent::Scroll(100));
    s.set_rows(rows());
    let a = click(&mut s, ROW0.0, ROW0.1, Button::Left, false);
    assert!(
        matches!(a[..], [UiAction::VaultTake { key: 1, .. }]),
        "shrinking rows resets the window"
    );
}

#[test]
fn drawing_does_not_panic_and_emits_commands() {
    let s = screen();
    let mut out = DrawList::default();
    s.draw(&mut out);
    assert!(!out.cmds.is_empty());
}
