use super::crash_banner::{CrashBanner, CrashBannerView};
use crate::draw::DrawList;
use crate::input::{Button, Key, UiEvent};
use crate::title::TitleAction;

fn sample() -> CrashBanner {
    CrashBanner {
        file_name: "crash-1700000000.txt".into(),
        report: "=== Crash Report ===\nhas_seed: true\nmessage: boom".into(),
    }
}

#[test]
fn banner_opens_viewer_and_dismiss_emits_action() {
    let mut view = CrashBannerView::new((1280.0, 800.0));
    view.set_banner(Some(sample()));
    assert!(view.banner().is_some());
    assert!(!view.is_open());

    let (view_btn, dismiss_btn) = view.banner_buttons();
    view.event(&UiEvent::Move {
        x: view_btn.x + 4.0,
        y: view_btn.y + 4.0,
    });
    let (actions, consumed) = view.event(&UiEvent::Press {
        button: Button::Left,
        shift: false,
    });
    assert!(consumed);
    assert!(actions.is_empty());
    assert!(view.is_open());

    let mut list = DrawList::default();
    view.draw_modal(&mut list);
    assert!(list.cmds.len() > 4);

    let (_, consumed) = view.event(&UiEvent::Key(Key::Escape));
    assert!(consumed);
    assert!(!view.is_open());
    assert!(view.banner().is_some());

    view.event(&UiEvent::Move {
        x: dismiss_btn.x + 4.0,
        y: dismiss_btn.y + 4.0,
    });
    let (actions, consumed) = view.event(&UiEvent::Press {
        button: Button::Left,
        shift: false,
    });
    assert!(consumed);
    assert_eq!(
        actions,
        vec![TitleAction::DismissCrashBanner {
            file_name: "crash-1700000000.txt".into(),
        }]
    );
    assert!(view.banner().is_none());
}
