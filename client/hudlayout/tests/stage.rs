use mw_hudlayout::{Layer, Rect, Shift, Stage};

fn screen() -> Rect {
    Rect::new(0., 0., 400., 300.)
}

#[test]
fn free_spot_is_kept() {
    let mut s = Stage::new(screen(), 4.);
    let r = s.place(
        "status",
        Layer::Info,
        Rect::new(10., 270., 100., 20.),
        Shift::Up,
    );
    assert_eq!(r, Rect::new(10., 270., 100., 20.));
}

#[test]
fn status_moves_above_hotbar_when_window_is_narrow() {
    let mut s = Stage::new(screen(), 4.);
    s.reserve("hotbar", Layer::Hud, Rect::new(20., 260., 360., 36.));
    let r = s.place(
        "status",
        Layer::Info,
        Rect::new(12., 270., 100., 20.),
        Shift::Up,
    );
    assert!(!r.overlaps(&Rect::new(20., 260., 360., 36.)));
    assert_eq!(r.y, 260. - 4. - 20.);
    assert_eq!(r.x, 12.);
}

#[test]
fn stacked_blockers_are_all_cleared() {
    let mut s = Stage::new(screen(), 4.);
    s.reserve("hotbar", Layer::Hud, Rect::new(0., 260., 400., 36.));
    s.reserve("bars", Layer::Hud, Rect::new(0., 240., 400., 16.));
    let r = s.place("n", Layer::Toast, Rect::new(10., 250., 50., 20.), Shift::Up);
    assert!(r.bottom() <= 240. - 4. + 1e-3);
}

#[test]
fn falls_back_to_opposite_side_when_edge_reached() {
    let mut s = Stage::new(screen(), 4.);
    s.reserve("top", Layer::Hud, Rect::new(0., 0., 400., 30.));
    let r = s.place("x", Layer::Info, Rect::new(10., 10., 50., 20.), Shift::Up);
    assert_eq!(r.y, 34.);
}

#[test]
fn higher_layers_are_not_dodged() {
    let mut s = Stage::new(screen(), 4.);
    s.reserve("inv", Layer::Panel, Rect::new(50., 50., 300., 200.));
    let want = Rect::new(60., 60., 50., 20.);
    assert_eq!(s.place("hud", Layer::Hud, want, Shift::Up), want);
    assert!(s.covered(Layer::Hud, &want));
}

#[test]
fn panels_do_not_move_and_block_input() {
    let mut s = Stage::new(screen(), 4.);
    s.reserve("hotbar", Layer::Hud, Rect::new(0., 100., 400., 50.));
    let want = Rect::new(50., 100., 100., 100.);
    assert_eq!(s.place("inv", Layer::Panel, want, Shift::Up), want);
    assert!(s.input_blocked_at(60., 110.));
    assert!(!s.input_blocked_at(5., 110.));
}

#[test]
fn topmost_and_paint_order_follow_layer_then_registration() {
    let mut s = Stage::new(screen(), 0.);
    s.reserve("a", Layer::Info, Rect::new(0., 0., 100., 100.));
    s.reserve("p", Layer::Panel, Rect::new(0., 0., 100., 100.));
    s.reserve("b", Layer::Info, Rect::new(0., 0., 100., 100.));
    assert_eq!(s.topmost_at(5., 5.).unwrap().id, "p");
    let order: Vec<_> = s.paint_order().iter().map(|e| e.id).collect();
    assert_eq!(order, ["a", "b", "p"]);
    assert!(s.topmost_at(200., 200.).is_none());
}

#[test]
fn result_is_clamped_into_screen() {
    let mut s = Stage::new(screen(), 4.);
    let r = s.place("x", Layer::Info, Rect::new(380., 290., 50., 20.), Shift::Up);
    assert!(r.inside(&screen()));
}

#[test]
fn focus_goes_to_the_topmost_open_layer() {
    use mw_hudlayout::Focus;
    let none = Focus::new().with(false, Layer::Panel, "inv");
    assert!(!none.captured() && none.owner().is_none());
    let f = Focus::new()
        .with(true, Layer::Chat, "chat")
        .with(true, Layer::Panel, "inv");
    assert_eq!(f.owner(), Some((Layer::Panel, "inv")));
    assert!(f.owned_by("inv") && !f.owned_by("chat"));
    let f = f.with(true, Layer::Modal, "net");
    assert!(f.owned_by("net"));
}
