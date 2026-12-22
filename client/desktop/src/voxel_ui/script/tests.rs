use super::*;

fn items() -> ItemRegistry {
    mw_play::default_items().unwrap().0
}

fn panel(exit: Option<u8>, text: &str) -> Panel {
    Panel {
        target: Some((BlockPos::new(1, 2, 3), exit)),
        text: text.into(),
        ..Panel::default()
    }
}

#[test]
fn the_template_passes_something_and_saves_as_a_script_rule() {
    let items = items();
    let mut p = panel(Some(1), TEMPLATE);
    assert!(matches!(p.check(&items), Ok(n) if *n > 0));
    assert!(p.save(&items));
    assert_eq!(p.out, Some(rule_item(Some(1), &format!("lua:{TEMPLATE}"))));
}

#[test]
fn a_broken_script_is_reported_and_not_sent() {
    let items = items();
    let mut p = panel(None, "function accept(item) return");
    assert!(p.check(&items).is_err());
    assert!(!p.save(&items));
    assert_eq!(p.out, None);
}

#[test]
fn removing_clears_the_list_at_that_place() {
    let mut p = panel(None, "");
    p.remove();
    assert_eq!(p.out, Some(filter_item(&[])));
    let mut p = panel(Some(0), "");
    p.remove();
    assert_eq!(p.out, Some(list_item(0, &[])));
}
