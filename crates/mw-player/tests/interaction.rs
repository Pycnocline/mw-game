use glam::{Vec2, Vec3};
use mw_player::testing::GridView;
use mw_player::CellVec;
use mw_player::{
    crack_stage, raycast, right_click, Aabb, FrameInput, Hotbar, Look, Mining, MiningEvent, Player,
    PlayerConfig, RepeatTimer, UseAction,
};

#[test]
fn raycast_reports_face_and_ignores_liquid() {
    let mut w = GridView::flat();
    w.block(0, 1, -3);
    w.liquids.insert(CellVec::new(0, 1, -2));
    let hit = raycast(&w, Vec3::new(0.5, 1.5, 0.5), Vec3::NEG_Z, 5.0).unwrap();
    assert_eq!(hit.cell, CellVec::new(0, 1, -3));
    assert_eq!(hit.normal, CellVec::Z);
    assert_eq!(hit.adjacent(), CellVec::new(0, 1, -2));
    assert!((hit.distance - 2.5).abs() < 1e-4);
    assert!(raycast(&w, Vec3::new(0.5, 1.5, 0.5), Vec3::NEG_Z, 2.0).is_none());
    let down = raycast(&w, Vec3::new(5.5, 3.5, 5.5), Vec3::NEG_Y, 10.0).unwrap();
    assert_eq!((down.cell.y, down.normal), (-1, CellVec::Y));
}

#[test]
fn raycast_diagonal_visits_every_cell() {
    let mut w = GridView::flat();
    w.block(2, 1, -2);
    let hit = raycast(&w, Vec3::new(0.5, 1.5, 0.5), Vec3::new(1.0, 0.0, -1.0), 6.0).unwrap();
    assert_eq!(hit.cell, CellVec::new(2, 1, -2));
}

#[test]
fn look_clamps_pitch_and_turns_right() {
    let cfg = PlayerConfig::default();
    let mut l = Look::default();
    l.apply(Vec2::new(0.0, -100000.0), &cfg);
    assert!((l.pitch - cfg.pitch_limit).abs() < 1e-6);
    let mut l = Look::default();
    l.apply(Vec2::new(100.0, 0.0), &cfg);
    assert!(l.direction().x > 0.0 && l.direction().z < 0.0);
}

#[test]
fn mining_needs_hold_and_resets_on_new_target() {
    let mut w = GridView::flat();
    w.block(0, 1, -2);
    w.block(1, 1, -2);
    w.hard.insert(CellVec::new(1, 1, -2));
    let cfg = PlayerConfig::default();
    let o = Vec3::new(0.5, 1.5, 0.5);
    let a = raycast(&w, o, Vec3::NEG_Z, 5.0).unwrap();
    let mut m = Mining::default();
    let mut ev = MiningEvent::Idle;
    for _ in 0..40 {
        ev = m.update(&w, &cfg, Some(&a), true, false, None, 0.02);
    }
    assert!(matches!(ev, MiningEvent::Progress { fraction, .. } if (0.7..0.9).contains(&fraction)));
    assert_eq!(
        m.update(&w, &cfg, Some(&a), false, false, None, 0.02),
        MiningEvent::Idle
    );
    let mut broke = None;
    for _ in 0..60 {
        if let MiningEvent::Break(c) = m.update(&w, &cfg, Some(&a), true, false, None, 0.02) {
            broke = Some(c);
            break;
        }
    }
    assert_eq!(
        broke,
        Some(CellVec::new(0, 1, -2)),
        "progress restarted after release"
    );
    // 不可破坏的方块永远 Idle
    let b = raycast(&w, o, Vec3::new(1.0, 0.0, -2.0), 5.0).unwrap();
    assert_eq!(b.cell, CellVec::new(1, 1, -2));
    for _ in 0..200 {
        assert_eq!(
            m.update(&w, &cfg, Some(&b), true, false, None, 0.02),
            MiningEvent::Idle
        );
    }
    assert_eq!(
        (crack_stage(0.0), crack_stage(0.55), crack_stage(1.0)),
        (0, 5, 9)
    );
}

#[test]
fn instant_blocks_break_with_repeat_delay() {
    let mut w = GridView::flat();
    w.break_time = 0.0;
    w.block(0, 1, -2);
    let cfg = PlayerConfig::default();
    let hit = raycast(&w, Vec3::new(0.5, 1.5, 0.5), Vec3::NEG_Z, 5.0).unwrap();
    let mut m = Mining::default();
    assert_eq!(
        m.update(&w, &cfg, Some(&hit), true, false, None, 0.01),
        MiningEvent::Break(CellVec::new(0, 1, -2))
    );
    assert_eq!(
        m.update(&w, &cfg, Some(&hit), true, false, None, 0.1),
        MiningEvent::Idle
    );
    assert!(matches!(
        m.update(&w, &cfg, Some(&hit), true, false, None, 0.2),
        MiningEvent::Break(_)
    ));
}

#[test]
fn right_click_rules() {
    let mut w = GridView::flat();
    w.block(0, 1, -2);
    w.usable.insert(CellVec::new(0, 1, -2));
    let cfg = PlayerConfig::default();
    let body = Aabb::from_feet(Vec3::new(0.5, 0.0, 0.5), cfg.radius, cfg.height);
    let hit = raycast(&w, Vec3::new(0.5, 1.5, 0.5), Vec3::NEG_Z, 5.0).unwrap();
    assert_eq!(
        right_click(&w, &hit, false, true, Some(&body)),
        Some(UseAction::Use(hit.cell))
    );
    assert_eq!(
        right_click(&w, &hit, true, true, Some(&body)),
        Some(UseAction::Place(CellVec::new(0, 1, -1)))
    );
    assert_eq!(
        right_click(&w, &hit, true, false, Some(&body)),
        None,
        "no block in hand"
    );
    // 脚下的格不能放，会卡住自己
    let down = raycast(&w, Vec3::new(0.5, 1.5, 0.5), Vec3::NEG_Y, 5.0).unwrap();
    assert_eq!(right_click(&w, &down, true, true, Some(&body)), None);
    let mut t = RepeatTimer::default();
    assert!(t.tick(true, true, 0.2, 0.01));
    assert!(!t.tick(false, true, 0.2, 0.1));
    assert!(t.tick(false, true, 0.2, 0.11));
}

#[test]
fn hotbar_wraps_and_ignores_bad_keys() {
    let mut h = Hotbar::default();
    h.scroll(-1);
    assert_eq!(h.selected(), 8);
    h.scroll(1);
    assert_eq!(h.selected(), 0);
    h.select(4);
    h.select(9);
    assert_eq!(h.selected(), 4);
}

#[test]
fn player_frame_produces_targets_and_commands() {
    let mut w = GridView::flat();
    w.block(0, 1, -3);
    let mut p = Player::new(Vec3::new(0.5, 0.0, 0.5), PlayerConfig::default());
    p.look.pitch = 0.0;
    let input = FrameInput {
        attack_held: true,
        use_pressed: true,
        holds_block: true,
        slot_key: Some(2),
        ..Default::default()
    };
    let mut out = p.update(&w, &input, 1.0 / 60.0);
    for _ in 0..80 {
        out = p.update(
            &w,
            &FrameInput {
                attack_held: true,
                ..input
            },
            1.0 / 60.0,
        );
        if matches!(out.mining, MiningEvent::Break(_)) {
            break;
        }
    }
    assert_eq!(p.hotbar.selected(), 2);
    assert_eq!(out.target.map(|h| h.cell), Some(CellVec::new(0, 1, -3)));
    assert!(matches!(out.mining, MiningEvent::Break(c) if c == CellVec::new(0, 1, -3)));
}

#[test]
fn mining_reports_progress_for_the_crack_overlay() {
    let mut w = GridView::flat();
    w.block(0, 1, -2);
    let cfg = PlayerConfig::default();
    let hit = raycast(&w, Vec3::new(0.5, 1.5, 0.5), Vec3::NEG_Z, 5.0).unwrap();
    let mut m = Mining::default();
    assert_eq!(m.current(), None);
    m.update(&w, &cfg, Some(&hit), true, false, None, 0.25);
    assert_eq!(m.current(), Some((hit.cell, 0.25)));
    m.update(&w, &cfg, Some(&hit), false, false, None, 0.1);
    assert_eq!(m.current(), None);
}

/// 一堵硬墙：生存里要挖很久，创造里一下就破。
fn wall_hit() -> (GridView, mw_player::Hit) {
    let mut w = GridView::flat();
    w.block(0, 1, -2);
    w.block(0, 1, -3);
    w.break_time = 100.0;
    let hit = raycast(&w, Vec3::new(0.5, 1.5, 0.5), Vec3::NEG_Z, 5.0).expect("hit");
    (w, hit)
}

#[test]
fn creative_break_is_instant_and_repeats_on_its_own_delay() {
    let (w, hit) = wall_hit();
    let cfg = PlayerConfig::default();
    let mut m = Mining::default();
    assert_eq!(
        m.update(&w, &cfg, Some(&hit), true, true, None, 0.016),
        MiningEvent::Break(hit.cell),
        "按下的第一帧就破，不管方块多硬"
    );
    let mut breaks = 0;
    let mut t = 0.0;
    while t < 1.0 {
        if let MiningEvent::Break(_) = m.update(&w, &cfg, Some(&hit), true, true, None, 0.016) {
            breaks += 1;
        }
        t += 0.016;
    }
    assert!(
        (5..=7).contains(&breaks),
        "按住 1 秒按 0.15 秒间隔该破 6 次左右，实际 {breaks}"
    );
    // 松开后再按，第一下立刻生效，不用等间隔。
    m.update(&w, &cfg, Some(&hit), false, true, None, 0.016);
    assert_eq!(
        m.update(&w, &cfg, Some(&hit), true, true, None, 0.016),
        MiningEvent::Break(hit.cell)
    );
}

#[test]
fn survival_mining_still_takes_time_on_hard_blocks() {
    let (w, hit) = wall_hit();
    let cfg = PlayerConfig::default();
    let mut m = Mining::default();
    for _ in 0..30 {
        let ev = m.update(&w, &cfg, Some(&hit), true, false, None, 0.016);
        assert!(!matches!(ev, MiningEvent::Break(_)), "硬方块不该半秒内挖开");
    }
}

#[test]
fn holding_a_weapon_never_mines() {
    let (w, _) = wall_hit();
    let mut p = Player::new(Vec3::new(0.5, 0.0, 0.5), PlayerConfig::default());
    let attack = |weapon| FrameInput {
        attack_held: true,
        creative_break: true,
        holds_weapon: weapon,
        ..Default::default()
    };
    p.look.yaw = 0.0;
    p.look.pitch = 0.0;
    p.update(&w, &FrameInput::default(), 0.2);
    let swing = p.update(&w, &attack(true), 0.016);
    assert_eq!(swing.mining, MiningEvent::Idle);
    let dig = p.update(&w, &attack(false), 0.016);
    assert!(
        matches!(dig.mining, MiningEvent::Break(_)),
        "{:?}",
        dig.mining
    );
}

#[test]
fn flying_with_shift_held_still_uses_the_block_in_front() {
    let mut w = GridView::flat();
    w.block(0, 6, -3);
    w.usable.insert(CellVec::new(0, 6, -3));
    for (flying, sneak, expect_use) in [(true, true, true), (false, true, false)] {
        let mut p = Player::new(Vec3::new(0.5, 5.0, 0.5), PlayerConfig::default());
        p.look.pitch = 0.0;
        p.body.can_fly = true;
        p.body.flying = flying;
        let input = FrameInput {
            use_pressed: true,
            holds_block: true,
            movement: mw_player::MoveInput {
                sneak,
                ..Default::default()
            },
            ..Default::default()
        };
        let out = p.update(&w, &input, 1.0 / 60.0);
        let used = matches!(out.action, Some(UseAction::Use(_)));
        assert_eq!(
            used, expect_use,
            "flying={flying} sneak={sneak} {:?} {:?}",
            out.action, out.target
        );
    }
}
