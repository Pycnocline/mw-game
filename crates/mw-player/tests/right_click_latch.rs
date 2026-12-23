//! 验证右键按住锁存（Use 与 Place 互不切换）及 `Player::reset_input_state` 复位行为。

use glam::Vec3;
use mw_player::testing::GridView;
use mw_player::CellVec;
use mw_player::{FrameInput, MoveInput, Player, PlayerConfig, UseAction};

fn setup_world() -> GridView {
    let mut w = GridView::flat();
    // 正前方可交互方块
    w.block(0, 1, -2);
    w.usable.insert(CellVec::new(0, 1, -2));
    // 右侧普通方块（转头后可放置）
    w.block(2, 1, 0);
    w
}

#[test]
fn holding_use_fires_once_and_never_switches_to_place() {
    let w = setup_world();
    let cfg = PlayerConfig::default();
    let dt = cfg.place_repeat_delay + 0.05;
    let mut p = Player::new(Vec3::new(0.5, 0.0, 0.5), cfg);
    p.look.yaw = 0.0;
    p.look.pitch = 0.0;

    let press = FrameInput {
        use_pressed: true,
        use_held: true,
        holds_block: true,
        ..Default::default()
    };
    let first = p.update(&w, &press, 0.016);
    assert_eq!(first.action, Some(UseAction::Use(CellVec::new(0, 1, -2))));

    let hold = FrameInput {
        use_pressed: false,
        use_held: true,
        holds_block: true,
        ..Default::default()
    };
    for _ in 0..5 {
        assert_eq!(
            p.update(&w, &hold, dt).action,
            None,
            "按住期间不重复触发 Use"
        );
    }

    // 转向普通方块仍保持 Use 锁存，不切换到 Place
    p.look.yaw = std::f32::consts::FRAC_PI_2;
    assert_eq!(
        p.update(&w, &hold, dt).action,
        None,
        "从可交互方块转开后按住不切换为 Place"
    );

    // 松开后再次点击，重新评估为 Place
    p.update(&w, &FrameInput::default(), 0.016);
    let again = p.update(&w, &press, 0.016);
    assert_eq!(again.action, Some(UseAction::Place(CellVec::new(1, 1, 0))));
}

#[test]
fn holding_place_repeats_and_never_switches_to_use() {
    let w = setup_world();
    let cfg = PlayerConfig::default();
    let dt = cfg.place_repeat_delay + 0.05;
    let mut p = Player::new(Vec3::new(0.5, 0.0, 0.5), cfg);
    // 先面向右侧普通方块
    p.look.yaw = std::f32::consts::FRAC_PI_2;
    p.look.pitch = 0.0;

    let press = FrameInput {
        use_pressed: true,
        use_held: true,
        holds_block: true,
        ..Default::default()
    };
    assert_eq!(
        p.update(&w, &press, 0.016).action,
        Some(UseAction::Place(CellVec::new(1, 1, 0)))
    );

    let hold = FrameInput {
        use_pressed: false,
        use_held: true,
        holds_block: true,
        ..Default::default()
    };
    // 超过重复间隔后允许继续放置
    assert_eq!(
        p.update(&w, &hold, dt).action,
        Some(UseAction::Place(CellVec::new(1, 1, 0)))
    );

    // 准星扫过可交互方块时不触发 Use
    p.look.yaw = 0.0;
    assert_eq!(
        p.update(&w, &hold, dt).action,
        None,
        "放置模式按住期间扫过可交互方块不应切为 Use"
    );

    // 松开并重新按下可交互方块，正常触发 Use
    p.update(&w, &FrameInput::default(), 0.016);
    assert_eq!(
        p.update(&w, &press, 0.016).action,
        Some(UseAction::Use(CellVec::new(0, 1, -2)))
    );
}

#[test]
fn holding_from_air_never_fires_use_when_sweeping_onto_usable_block() {
    let w = setup_world();
    let cfg = PlayerConfig::default();
    let dt = cfg.place_repeat_delay + 0.05;
    let mut p = Player::new(Vec3::new(0.5, 0.0, 0.5), cfg);
    // 面向空旷的左上方
    p.look.yaw = -std::f32::consts::FRAC_PI_2;
    p.look.pitch = 0.0;

    for holds_block in [false, true] {
        let press = FrameInput {
            use_pressed: true,
            use_held: true,
            holds_block,
            ..Default::default()
        };
        assert_eq!(p.update(&w, &press, 0.016).action, None);

        p.look.yaw = 0.0;
        let hold = FrameInput {
            use_pressed: false,
            use_held: true,
            holds_block,
            ..Default::default()
        };
        assert_eq!(
            p.update(&w, &hold, dt).action,
            None,
            "holds_block={holds_block}: 从空气按住扫到可交互方块不触发 Use"
        );
        p.update(&w, &FrameInput::default(), 0.016);
        p.look.yaw = -std::f32::consts::FRAC_PI_2;
    }
}

#[test]
fn reset_input_state_clears_sprint_double_tap_and_use_latch() {
    let w = setup_world();
    let cfg = PlayerConfig::default();
    let dt = cfg.place_repeat_delay + 0.05;
    let mut p = Player::new(Vec3::new(0.5, 0.0, 0.5), cfg);
    p.body.can_fly = true;
    p.look.yaw = std::f32::consts::FRAC_PI_2;
    p.look.pitch = 0.0;

    // 触发疾跑锁定 + 第一次跳跃连按 + 放置模式锁存
    let start = FrameInput {
        movement: MoveInput {
            forward: 1.0,
            jump: true,
            ..Default::default()
        },
        sprint_pressed: true,
        use_pressed: true,
        use_held: true,
        holds_block: true,
        ..Default::default()
    };
    let out = p.update(&w, &start, 0.016);
    assert_eq!(out.action, Some(UseAction::Place(CellVec::new(1, 1, 0))));
    assert!(p.body.fov_boost > 0.0 || p.camera().fov_scale >= 1.0);

    // 复位所有输入状态
    p.reset_input_state();

    // 紧接着按住空格不应被判定为双击飞行
    let next = FrameInput {
        movement: MoveInput {
            forward: 1.0,
            jump: true,
            ..Default::default()
        },
        use_held: true,
        holds_block: true,
        ..Default::default()
    };
    let after = p.update(&w, &next, 0.05);
    assert!(!p.body.flying, "复位后单次按空格不应切换飞行");
    assert_eq!(after.action, None, "复位后未重新按下右键不应继续放置");

    // 疾跑锁定也应被清掉：前向跑两步后 fov_boost 保持为 0
    for _ in 0..5 {
        p.update(
            &w,
            &FrameInput {
                movement: MoveInput {
                    forward: 1.0,
                    ..Default::default()
                },
                ..Default::default()
            },
            0.05,
        );
    }
    assert_eq!(p.body.fov_boost, 0.0, "复位后不应残留疾跑锁定状态");
    assert_eq!(
        p.update(
            &w,
            &FrameInput {
                use_held: true,
                holds_block: true,
                ..Default::default()
            },
            dt,
        )
        .action,
        None
    );
}
