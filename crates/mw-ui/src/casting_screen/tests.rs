use super::*;

fn view() -> CastingView {
    let mut cells = vec![CastCell::Sand; 30 * 16];
    cells[8 * 30] = CastCell::Channel;
    CastingView {
        width: 30,
        cells,
        tabs: vec!["a".into(), "b".into()],
        tab: 0,
        tin: "tin".into(),
        lines: vec!["x".into()],
        warn: false,
        learned: false,
        ready: true,
        flow: Vec::new(),
    }
}

fn go(s: &mut CastingScreen, x: u8, y: u8) -> Vec<UiAction> {
    let (b, c) = (s.bed(), s.cell);
    s.event(&UiEvent::Move {
        x: b.x + (f32::from(x) + 0.5) * c,
        y: b.y + (f32::from(y) + 0.5) * c,
    })
}

const PRESS: UiEvent = UiEvent::Press {
    button: Button::Left,
    shift: false,
};

#[test]
fn dragging_digs_a_connected_channel_and_stops_on_release() {
    let mut s = CastingScreen::new((800.0, 600.0), view());
    assert!(go(&mut s, 2, 3).is_empty());
    let dig = |x, y| UiAction::Casting(CastingCmd::Dig((x, y), true));
    assert_eq!(s.event(&PRESS), [dig(2, 3)]);
    let got = go(&mut s, 5, 4);
    assert_eq!(got.first(), Some(&dig(2, 3)));
    assert_eq!(got.last(), Some(&dig(5, 4)));
    assert_eq!(got.len(), 5, "一次只跨一边：{got:?}");
    s.event(&UiEvent::Release {
        button: Button::Left,
    });
    assert!(go(&mut s, 9, 9).is_empty());
    go(&mut s, 0, 8);
    let fill = UiAction::Casting(CastingCmd::Dig((0, 8), false));
    assert_eq!(s.event(&PRESS), [fill], "点挖开的格是填回");
}

#[test]
fn buttons_report_their_commands_and_disabled_ones_stay_silent() {
    for size in [(640.0, 360.0), (1280.0, 720.0)] {
        let mut s = CastingScreen::new(size, view());
        assert!(s.rect.right() <= size.0 && s.rect.bottom() <= size.1);
        for (r, on, _, cmd) in s.controls() {
            s.event(&UiEvent::Move {
                x: r.x + r.w / 2.0,
                y: r.y + r.h / 2.0,
            });
            let want = cmd.map_or(UiAction::Closed, UiAction::Casting);
            let want: Vec<_> = on.then_some(want).into_iter().collect();
            assert_eq!(s.event(&PRESS), want);
        }
        assert_eq!(s.event(&UiEvent::Key(Key::Escape)), [UiAction::Closed]);
    }
}

#[test]
fn casting_sounds_distinguish_tab_click_denied_and_back() {
    let mut v = view();
    v.ready = false;
    let mut s = CastingScreen::new((800.0, 600.0), v);
    let mut out = DrawList::default();
    s.draw(&mut out);
    assert!(s.take_sounds().is_empty());
    let controls = s.controls();
    let click_ctl = |s: &mut CastingScreen, r: Rect| {
        s.event(&UiEvent::Move {
            x: r.x + r.w / 2.0,
            y: r.y + r.h / 2.0,
        });
        s.event(&PRESS)
    };
    click_ctl(&mut s, controls[1].0);
    assert_eq!(s.take_sounds(), [UiSound::Tab]);
    let pour = controls
        .iter()
        .find(|c| matches!(c.3, Some(CastingCmd::Pour)))
        .unwrap()
        .0;
    assert!(click_ctl(&mut s, pour).is_empty());
    assert_eq!(s.take_sounds(), [UiSound::Denied]);
    let close = controls.last().unwrap().0;
    assert_eq!(click_ctl(&mut s, close), [UiAction::Closed]);
    assert_eq!(s.take_sounds(), [UiSound::Back]);
}

#[test]
fn hot_metal_appears_in_flow_order() {
    let mut s = CastingScreen::new((800.0, 600.0), view());
    let mut v = view();
    v.flow = vec![(240, 0), (241, 1), (242, 26)];
    let count = |s: &CastingScreen| {
        let mut out = DrawList::default();
        s.draw(&mut out);
        out.cmds.len()
    };
    s.show(v.clone(), 0.0);
    let first = count(&s);
    s.show(v.clone(), 1.0);
    assert_eq!(count(&s), first + 1);
    s.show(v.clone(), flow_seconds(&v.flow));
    assert_eq!(count(&s), first + 2);
}
