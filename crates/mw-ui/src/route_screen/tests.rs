use super::*;

const PRESS: UiEvent = UiEvent::Press {
    button: Button::Left,
    shift: false,
};

fn screen() -> RouteScreen {
    let config = [
        "route:kits:0",
        "route:add:supply:*:0",
        "route:add:maintain:copper_dust:12",
        "route:order:iron_dust:3",
    ]
    .map(String::from);
    let cands = vec![
        (ItemId(1), "iron_dust".to_owned()),
        (ItemId(2), "tin_dust".to_owned()),
    ];
    RouteScreen::new((800.0, 600.0), "调度节点".into(), &config, 3, cands)
}

fn click(s: &mut RouteScreen, at: impl Fn(&RouteScreen) -> Rect) -> Vec<UiAction> {
    let r = at(s);
    s.event(&UiEvent::Move {
        x: r.x + r.w / 2.0,
        y: r.y + r.h / 2.0,
    });
    s.event(&PRESS)
}

fn lines(actions: Vec<UiAction>) -> Vec<String> {
    match actions.into_iter().next() {
        Some(UiAction::ApplyRoute(c)) => c.lines,
        other => panic!("不是应用：{other:?}"),
    }
}

#[test]
fn enter_applies_the_current_config_without_orders() {
    // 现有设置原样回来，前面补清空和扩位件，下单那行不在。
    let got = lines(screen().event(&UiEvent::Key(Key::Enter)));
    assert_eq!(
        got,
        [
            "route:clear",
            "route:kits:0",
            "route:add:supply:*:0",
            "route:add:maintain:copper_dust:12"
        ]
    );
}

#[test]
fn delete_then_add_with_a_picked_item_and_amount() {
    let mut s = screen();
    click(&mut s, |s| s.del_btn(0));
    // 数值：+10 两次再 -1 得 19；选第二个候选（tin_dust）；点“维持”（第 3 个加钮）。
    let steps = s.step_btns();
    click(&mut s, |_| steps[3]);
    click(&mut s, |_| steps[3]);
    click(&mut s, |_| steps[1]);
    click(&mut s, |s| s.cand_cells()[1]);
    click(&mut s, |s| s.add_btns()[2]);
    let got = lines(s.event(&UiEvent::Key(Key::Enter)));
    assert_eq!(
        got,
        [
            "route:clear",
            "route:kits:0",
            "route:add:maintain:copper_dust:12",
            "route:add:maintain:tin_dust:19"
        ]
    );
}

#[test]
fn maintain_needs_an_item_and_capacity_is_respected() {
    let mut s = screen();
    // 没选物品，维持加不进去；请求台不需要物品，三个位置只剩一个。
    click(&mut s, |s| s.add_btns()[2]);
    assert_eq!(s.mods.len(), 2);
    click(&mut s, |s| s.add_btns()[3]);
    click(&mut s, |s| s.add_btns()[3]);
    assert_eq!(s.mods, ["supply:*:0", "maintain:copper_dust:12", "desk"]);
    // 加一个扩位件后多一位；减回去会截掉放不下的。
    click(&mut s, |s| s.kit_btns().1);
    click(&mut s, |s| s.add_btns()[5]);
    assert_eq!(s.mods.len(), 4);
    click(&mut s, |s| s.kit_btns().0);
    assert_eq!(s.mods.len(), 3);
}

#[test]
fn escape_and_cancel_close_without_applying() {
    let mut s = screen();
    assert_eq!(s.event(&UiEvent::Key(Key::Escape)), [UiAction::Closed]);
    let cancel = s.bottom_btns().1;
    assert_eq!(click(&mut s, |_| cancel), [UiAction::Closed]);
}

#[test]
fn disk_commands_are_single_operations_and_do_not_apply_pending_edits() {
    let mut s = screen();
    s.show_disk(false, Some(5));
    assert!(click(&mut s, |s| s.hand_button(1)).is_empty());
    assert_eq!(s.take_sounds(), [UiSound::Denied]);
    assert!(click(&mut s, |s| s.hand_button(2)).is_empty());
    assert_eq!(s.take_sounds(), [UiSound::Denied]);
    assert_eq!(lines(click(&mut s, |s| s.hand_button(0))), ["disk:write"]);
    assert_eq!(s.take_sounds(), [UiSound::Click]);
    s.show_disk(true, None);
    assert!(click(&mut s, |s| s.hand_button(2)).is_empty());
    assert_eq!(lines(click(&mut s, |s| s.hand_button(1))), ["disk:load"]);
    s.show_disk(true, Some(5));
    assert_eq!(lines(click(&mut s, |s| s.hand_button(2))), ["disk:copy:5"]);
}

#[test]
fn binding_needs_an_explicit_click_and_does_not_edit_the_desk() {
    let mut s = screen();
    s.show_order(false);
    assert!(!s.typing());
    assert!(s.event(&UiEvent::Key(Key::Enter)).is_empty());
    assert_eq!(lines(click(&mut s, |s| s.bottom_btns().0)), ["remote:bind"]);
    assert_eq!(click(&mut s, |s| s.bottom_btns().1), [UiAction::Closed]);
}

#[test]
fn bound_order_takes_one_item_and_a_positive_quantity() {
    let mut s = screen();
    s.show_order(true);
    assert!(s.typing());
    assert!(s.event(&UiEvent::Key(Key::Enter)).is_empty());
    click(&mut s, |s| s.cand_cells()[1]);
    click(&mut s, |s| s.step_btns()[0]);
    click(&mut s, |s| s.step_btns()[3]);
    assert_eq!(
        lines(click(&mut s, |s| s.bottom_btns().0)),
        ["remote:order:tin_dust:11"]
    );
    for c in "Copper_Dust:x".chars() {
        s.event(&UiEvent::Char(c));
    }
    s.event(&UiEvent::Key(Key::Backspace));
    assert_eq!(
        lines(s.event(&UiEvent::Key(Key::Enter))),
        ["remote:order:copper_dust:11"]
    );
}
