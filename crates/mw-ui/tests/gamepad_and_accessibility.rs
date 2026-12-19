use mw_ui::keybinds::accessibility::{Accessibility, HoldMode, LatchSlot, LatchState};
use mw_ui::keybinds::gamepad::{radial_deadzone, GridFocus, NavDir, PadBinds, PadButton};
use mw_ui::Action;

#[test]
fn radial_deadzone_handles_inside_edge_full_and_non_finite() {
    assert_eq!(radial_deadzone(0.0, 0.0, 0.15), (0.0, 0.0));
    assert_eq!(radial_deadzone(0.1, -0.05, 0.15), (0.0, 0.0));
    assert_eq!(radial_deadzone(0.15, 0.0, 0.15), (0.0, 0.0));

    let (fx, fy) = radial_deadzone(1.0, 0.0, 0.15);
    assert!((fx - 1.0).abs() < 1e-6);
    assert!(fy.abs() < 1e-6);

    let (mx, my) = radial_deadzone(0.575, 0.0, 0.15);
    assert!((mx - 0.5).abs() < 1e-5);
    assert!(my.abs() < 1e-6);

    // 斜向推满时向量长度归一化到 1.0。
    let (dx, dy) = radial_deadzone(1.0, 1.0, 0.2);
    assert!((dx.hypot(dy) - 1.0).abs() < 1e-5);
    assert!((dx - dy).abs() < 1e-6);

    // 非有限值归零，不向下游传播 NaN。
    assert_eq!(radial_deadzone(f32::NAN, f32::INFINITY, 0.15), (0.0, 0.0));
    let (nx, ny) = radial_deadzone(f32::NAN, 1.0, 0.15);
    assert_eq!(nx, 0.0);
    assert!((ny - 1.0).abs() < 1e-6);
    assert_eq!(radial_deadzone(0.05, 0.0, f32::NAN), (0.05, 0.0));
}

#[test]
fn pad_binds_swaps_conflicts_round_trips_json_and_resets() {
    let mut binds = PadBinds::default_binds();
    assert_eq!(binds.button_of(Action::Jump), Some(PadButton::South));
    assert_eq!(binds.action_of(PadButton::South), Some(Action::Jump));
    assert_eq!(PadButton::South.label(), "南面键");
    assert_eq!(PadButton::LeftBumper.label(), "左肩键");
    assert_eq!(PadButton::RightTrigger.label(), "右扳机");

    // 绑到空闲按键：不产生冲突。
    assert_eq!(binds.rebind(Action::ToggleMode, PadButton::Start), None);
    assert_eq!(binds.button_of(Action::ToggleMode), Some(PadButton::Start));

    // 绑到已有动作的按键：两者互换。
    assert_eq!(
        binds.rebind(Action::Jump, PadButton::East),
        Some(Action::Sneak)
    );
    assert_eq!(binds.button_of(Action::Jump), Some(PadButton::East));
    assert_eq!(binds.button_of(Action::Sneak), Some(PadButton::South));

    // 原本未绑定的动作抢占已绑按键：被抢占者变为未绑定。
    assert_eq!(
        binds.rebind(Action::DebugInfo, PadButton::Select),
        Some(Action::Map)
    );
    assert_eq!(binds.button_of(Action::DebugInfo), Some(PadButton::Select));
    assert_eq!(binds.button_of(Action::Map), None);

    // JSON 往返与旧空对象回落默认。
    let text = serde_json::to_string(&binds).unwrap();
    let loaded: PadBinds = serde_json::from_str(&text).unwrap();
    assert_eq!(loaded, binds);

    let fallback: PadBinds = serde_json::from_str("{}").unwrap();
    assert_eq!(fallback, PadBinds::default_binds());

    // 恢复默认。
    binds.reset();
    assert_eq!(binds, PadBinds::default_binds());
}

#[test]
fn grid_focus_supports_wrap_clamp_ragged_last_row_and_empty() {
    // 空网格与零列安全处理。
    let mut empty = GridFocus::new(4, 0, true);
    assert_eq!(empty.move_dir(NavDir::Right), 0);
    let mut zero_cols = GridFocus::new(0, 8, false);
    assert_eq!(zero_cols.move_dir(NavDir::Down), 0);

    // 参差末行：4 列共 6 格，行 0 = [0,1,2,3]，行 1 = [4,5]。
    let mut g = GridFocus::new(4, 6, false);
    assert_eq!(g.move_dir(NavDir::Left), 0);
    assert_eq!(g.move_dir(NavDir::Up), 0);
    g.index = 2;
    assert_eq!(g.move_dir(NavDir::Down), 5);
    assert_eq!(g.move_dir(NavDir::Down), 5);
    assert_eq!(g.move_dir(NavDir::Right), 5);
    assert_eq!(g.move_dir(NavDir::Up), 1);

    // 开启循环模式：行内与跨行首尾循环，末行不足时落到末格。
    let mut w = GridFocus::new(4, 6, true);
    assert_eq!(w.move_dir(NavDir::Left), 3);
    assert_eq!(w.move_dir(NavDir::Right), 0);
    w.index = 4;
    assert_eq!(w.move_dir(NavDir::Left), 5);
    assert_eq!(w.move_dir(NavDir::Right), 4);
    w.index = 2;
    assert_eq!(w.move_dir(NavDir::Up), 5);
    w.index = 5;
    assert_eq!(w.move_dir(NavDir::Down), 1);
}

#[test]
fn accessibility_clamps_values_and_loads_empty_json() {
    let default_cfg: Accessibility = serde_json::from_str("{}").unwrap();
    assert_eq!(default_cfg, Accessibility::default());
    assert_eq!(default_cfg.sneak_mode, HoldMode::Hold);
    assert_eq!(default_cfg.sprint_mode, HoldMode::Hold);
    assert!((default_cfg.stick_deadzone - 0.15).abs() < 1e-6);
    assert!((default_cfg.trigger_threshold - 0.4).abs() < 1e-6);

    let clamped = Accessibility {
        stick_deadzone: 0.9,
        trigger_threshold: 0.01,
        ..Accessibility::default()
    }
    .clamped();
    assert_eq!(clamped.stick_deadzone, 0.5);
    assert_eq!(clamped.trigger_threshold, 0.1);

    let non_finite = Accessibility {
        stick_deadzone: f32::NAN,
        trigger_threshold: f32::INFINITY,
        ..Accessibility::default()
    }
    .clamped();
    assert!((non_finite.stick_deadzone - 0.15).abs() < 1e-6);
    assert!((non_finite.trigger_threshold - 0.4).abs() < 1e-6);

    let high = Accessibility {
        stick_deadzone: -0.5,
        trigger_threshold: 1.5,
        ..Accessibility::default()
    }
    .clamped();
    assert_eq!(high.stick_deadzone, 0.0);
    assert_eq!(high.trigger_threshold, 0.95);
}

#[test]
fn latch_state_handles_hold_toggle_mode_switch_and_reset() {
    let mut latch = LatchState::default();
    let hold_cfg = Accessibility::default();
    assert!(latch.update(&hold_cfg, true, true, LatchSlot::Sneak));
    assert!(!latch.update(&hold_cfg, false, false, LatchSlot::Sneak));

    let toggle_cfg = Accessibility {
        sneak_mode: HoldMode::Toggle,
        sprint_mode: HoldMode::Toggle,
        toggle_attack: true,
        toggle_use: true,
        ..Accessibility::default()
    };
    assert!(latch.update(&toggle_cfg, true, true, LatchSlot::Sneak));
    assert!(latch.update(&toggle_cfg, false, false, LatchSlot::Sneak));
    assert!(latch.update(&toggle_cfg, true, true, LatchSlot::Sprint));
    assert!(latch.update(&toggle_cfg, true, true, LatchSlot::Attack));
    assert!(latch.update(&toggle_cfg, true, true, LatchSlot::Use));

    // 从切换切回按住时应立即清除残留锁存。
    assert!(!latch.update(&hold_cfg, false, false, LatchSlot::Sneak));
    assert!(!latch.sneak);

    // 暂停/失焦重置清空所有槽位。
    latch.reset();
    assert_eq!(latch, LatchState::default());
}
