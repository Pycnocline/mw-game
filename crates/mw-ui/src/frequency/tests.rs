//! 频码编辑、付费前隐藏货物、读回与取放命令。
use super::*;

fn screen(charge: Option<u8>, opened: bool) -> FrequencyScreen {
    let mut ui = Ui::new((800., 600.), Default::default());
    ui.show_frequency(FrequencyView {
        pos: [1, 2, 3],
        code: 1,
        charge,
        paired: true,
        stock: opened.then(|| vec![ItemStack::new(mw_items::ItemId(0), 5)]),
    });
    let crate::Screen::Frequency(s) = ui.screen else {
        panic!()
    };
    *s
}

fn click(s: &mut FrequencyScreen, r: Rect, button: Button) -> Vec<UiAction> {
    let (items, _) = mw_sandbox::builtin().unwrap();
    let p = PlayerInv::default();
    s.event(
        &UiEvent::Move {
            x: r.x + 2.,
            y: r.y + 2.,
        },
        &items,
        &p,
    );
    s.event(
        &UiEvent::Press {
            button,
            shift: false,
        },
        &items,
        &p,
    )
}

#[test]
fn frequency_buttons_clamp_and_choose_the_right_target() {
    for (charge, op) in [(None, "pair"), (Some(16), "tune")] {
        let mut s = screen(charge, false);
        let (minus, plus, apply) = (s.step(0), s.step(5), s.apply());
        assert!(click(&mut s, minus, Button::Left).is_empty());
        assert_eq!(s.edit, 1);
        for _ in 0..10 {
            click(&mut s, plus, Button::Left);
        }
        assert_eq!(s.edit, 999);
        assert_eq!(
            click(&mut s, apply, Button::Left),
            [UiAction::Frequency {
                pos: [1, 2, 3],
                spec: format!("freq:{op}:999")
            }]
        );
    }
}

#[test]
fn frequency_open_is_not_predicted_and_empty_bags_cannot_open() {
    let mut s = screen(Some(1), false);
    let (cell, apply) = (s.cell(0), s.apply());
    assert!(click(&mut s, cell, Button::Left).is_empty());
    assert_eq!(
        click(&mut s, apply, Button::Left),
        [UiAction::Frequency {
            pos: [1, 2, 3],
            spec: "freq:open:1".into()
        }]
    );
    assert!(click(&mut s, apply, Button::Left).is_empty());
    assert!(click(&mut screen(Some(0), false), apply, Button::Left).is_empty());
    for (button, n) in [(Button::Left, 5), (Button::Right, 1)] {
        let key = mw_sandbox::builtin()
            .unwrap()
            .0
            .get(mw_items::ItemId(0))
            .key
            .clone();
        assert_eq!(
            click(&mut screen(Some(0), true), cell, button),
            [UiAction::Frequency {
                pos: [1, 2, 3],
                spec: format!("freq:take:1:{key}:{n}")
            }]
        );
    }
}

#[test]
fn frequency_exit_revokes_paid_or_pending_open_only() {
    let expected = [
        UiAction::Frequency {
            pos: [1, 2, 3],
            spec: "freq:close:1".into(),
        },
        UiAction::Closed,
    ];
    let mut s = screen(Some(1), false);
    let apply = s.apply();
    click(&mut s, apply, Button::Left);
    assert_eq!(s.exit(), expected);
    assert_eq!(screen(Some(0), true).exit(), expected);
    assert_eq!(screen(Some(1), false).exit(), [UiAction::Closed]);
    assert_eq!(screen(None, true).exit(), [UiAction::Closed]);
}

#[test]
fn frequency_sounds_mark_waiting_and_clamped_steps_as_denied() {
    let mut s = screen(Some(1), false);
    let (minus, plus, apply) = (s.step(0), s.step(5), s.apply());
    click(&mut s, minus, Button::Left);
    assert_eq!(s.take_sounds(), [UiSound::Denied]);
    click(&mut s, plus, Button::Left);
    assert_eq!(s.take_sounds(), [UiSound::Click]);
    click(&mut s, apply, Button::Left);
    assert_eq!(s.take_sounds(), [UiSound::Click]);
    assert!(click(&mut s, apply, Button::Left).is_empty());
    assert_eq!(s.take_sounds(), [UiSound::Denied]);
}
