//! 加载页状态、单调进度、不确定动画与取消交互的单元测试。

use super::*;

const SIZE: (f32, f32) = (960.0, 600.0);

#[test]
fn indeterminate_highlight_moves_every_second_without_progress_updates() {
    let mut state = LoadingState::new(LoadingKind::Load, LoadingPhase::ScanSaves);
    assert_eq!(state.displayed_fraction(), None);
    let mut positions = vec![state.indeterminate_segment().0];
    for _ in 0..4 {
        state.advance(1.0);
        positions.push(state.indeterminate_segment().0);
    }
    for pair in positions.windows(2) {
        assert!(
            (pair[1] - pair[0]).abs() > 0.01,
            "segment did not visibly move: {positions:?}"
        );
    }
}

#[test]
fn determinate_progress_is_monotonic_and_never_reaches_full_before_ready() {
    let mut state = LoadingState::new(LoadingKind::Create, LoadingPhase::PrepareChunks);
    state.set_progress(5, 9);
    let first = state.displayed_fraction().unwrap();
    assert!((first - 5.0 / 9.0).abs() < 1e-4);

    // 同一阶段内回退值不能让进度条或计数文案倒退。
    state.set_progress(2, 9);
    assert_eq!(state.displayed_fraction(), Some(first));
    assert_eq!(state.phase_text(), "准备附近区块 5/9");

    // 即使完成数等于总数，未交还控制权前也不能显示 100%。
    state.set_progress(9, 9);
    let capped = state.displayed_fraction().unwrap();
    assert!(capped <= MAX_LOADING_FRACTION);
    assert!(capped < 1.0);

    // 切换新阶段重置进度。
    state.set_phase(LoadingPhase::Finishing);
    assert_eq!(state.displayed_fraction(), None);
}

#[test]
fn cancel_works_via_click_escape_and_focused_enter() {
    let mut screen = LoadingScreen::new(LoadingKind::Load, LoadingPhase::LoadWorld);
    let btn = screen.button_rect(SIZE);
    screen.event(
        SIZE,
        &UiEvent::Move {
            x: btn.x + btn.w * 0.5,
            y: btn.y + btn.h * 0.5,
        },
    );
    assert_eq!(
        screen.event(
            SIZE,
            &UiEvent::Press {
                button: Button::Left,
                shift: false,
            },
        ),
        Some(LoadingAction::Cancel)
    );
    assert_eq!(
        screen.event(SIZE, &UiEvent::Key(Key::Escape)),
        Some(LoadingAction::Cancel)
    );
    screen.event(SIZE, &UiEvent::Key(Key::Tab));
    assert_eq!(
        screen.event(SIZE, &UiEvent::Key(Key::Enter)),
        Some(LoadingAction::Cancel)
    );
}

#[test]
fn localized_labels_render_cleanly_in_both_languages() {
    let mut list = DrawList::default();
    let settings = Settings::default();
    let mut screen = LoadingScreen::new(LoadingKind::Create, LoadingPhase::PrepareChunks);
    screen.state.set_progress(5, 9);
    assert_eq!(screen.state.phase_text(), "准备附近区块 5/9");
    screen.draw(SIZE, &settings, &mut list);
    assert!(!list.cmds.is_empty());

    let mut loc = mw_core::i18n::default_localizer();
    loc.set_locale(mw_core::i18n::Locale::parse("en_us").unwrap());
    mw_core::i18n::with_override(loc, || {
        assert_eq!(screen.state.phase_text(), "Preparing nearby chunks 5/9");
        assert_eq!(
            crate::i18n::tr(LoadingKind::Create.title_key()),
            "Creating World"
        );
        assert_eq!(
            crate::i18n::tr(LoadingKind::Load.title_key()),
            "Loading World"
        );
    });
}
