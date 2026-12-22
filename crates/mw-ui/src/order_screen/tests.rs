use super::*;

fn press(s: &mut OrderScreen, r: Rect) -> Vec<UiAction> {
    s.event(&UiEvent::Move {
        x: r.x + r.w / 2.0,
        y: r.y + r.h / 2.0,
    });
    s.event(&UiEvent::Press {
        button: Button::Left,
        shift: false,
    })
}

#[test]
fn amount_is_typed_or_stepped_and_a_short_plan_cannot_start() {
    let mut s = OrderScreen::new((800.0, 600.0), 3);
    let plus_ten = s.step_rect(5);
    press(&mut s, plus_ten);
    assert_eq!(s.amount(), 10);
    let minus_one = s.step_rect(0);
    press(&mut s, minus_one);
    assert_eq!(s.amount(), 9);
    s.event(&UiEvent::Char('5'));
    assert_eq!(s.amount(), 95);
    let keep = s.keep_rect();
    assert_eq!(
        press(&mut s, keep),
        vec![UiAction::OrderKeep { item: 3, qty: 95 }]
    );
    let next = s.confirm_rect();
    assert_eq!(
        press(&mut s, next),
        vec![UiAction::OrderPlan { item: 3, qty: 95 }]
    );
    s.show_plan(Vec::new(), false);
    assert!(press(&mut s, next).is_empty(), "缺料不能开工");
    s.show_plan(Vec::new(), true);
    assert_eq!(
        press(&mut s, next),
        vec![UiAction::OrderStart { item: 3, qty: 95 }]
    );
    s.show_jobs(vec![OrderLine {
        id: 7,
        item: 3,
        qty: 95,
        done: 0,
        total: 2,
        status: String::new(),
        stuck: false,
        action: String::new(),
    }]);
    let cancel = s.cancel_rect(0);
    assert_eq!(press(&mut s, cancel), vec![UiAction::OrderCancel { id: 7 }]);
}
