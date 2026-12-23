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
    assert_eq!(
        view.take_sounds(),
        vec![
            crate::ui_audio::UiSound::Click,
            crate::ui_audio::UiSound::Back,
            crate::ui_audio::UiSound::Back,
        ]
    );
}

fn lum(c: crate::draw::Color) -> f32 {
    let ch = |v: u8| {
        let x = v as f32 / 255.0;
        if x <= 0.03928 {
            x / 12.92
        } else {
            ((x + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * ch(c.0) + 0.7152 * ch(c.1) + 0.0722 * ch(c.2)
}

#[test]
fn banner_text_has_high_contrast_under_every_look() {
    use super::crash_banner::banner_palette;
    use crate::skin::Look;
    for look in [Look::Raw, Look::Classic, Look::Light, Look::Dark] {
        let (bg, _edge, ink) = banner_palette(look);
        let (la, lb) = (lum(bg), lum(ink));
        let ratio = (la.max(lb) + 0.05) / (la.min(lb) + 0.05);
        assert!(ratio >= 4.5, "{look:?} 崩溃横幅对比度不足: {ratio:.2}");
    }
}
