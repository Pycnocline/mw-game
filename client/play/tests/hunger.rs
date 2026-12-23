//! 饥饿与进食：饱腹条随时间下降，右键长按吃东西，饱腹为 0 停止回复，创造模式不消耗。
#[allow(dead_code)]
mod common;
use common::cfg;
use mw_items::{ItemStack, PlayerInv};
use mw_play::default_items;
use mw_play::{DamageSource, Intensity, Mode, Survival, VoxelGame};
use mw_player::FrameInput;
use mw_world::BlockPos;
use std::time::{Duration, Instant};

fn settle(g: &mut VoxelGame) {
    let deadline = Instant::now() + Duration::from_secs(60);
    let loaded = |g: &VoxelGame| {
        let p = g.player().body.pos;
        let cell = BlockPos::new(
            p.x.floor() as i32,
            p.y.floor() as i32 - 1,
            p.z.floor() as i32,
        );
        g.block(cell).is_some()
    };
    while Instant::now() < deadline && !(g.player().body.on_ground && !g.teleporting() && loaded(g))
    {
        g.frame(&FrameInput::default(), 1. / 60.);
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn run(g: &mut VoxelGame, s: &mut Survival, input: FrameInput, seconds: f32) {
    let mut t = 0.0;
    while t < seconds {
        g.frame_with(&input, 0.05, s);
        t += 0.05;
    }
}

#[test]
fn bar_stays_full_when_idle_and_berries_refill_when_hungry() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    settle(&mut g);
    assert!(!g.set_diet(Intensity::Strict, false), "饮食强度已统一");
    assert!(!g.set_diet(Intensity::Relaxed, true), "饮食强度已统一");
    let (items, _) = default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let berry = items.id("berry").expect("有浆果");
    *inv.inv.slot_mut(0) = Some(ItemStack::new(berry, 3));
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    assert_eq!(g.hunger_view().bar, 20);
    run(&mut g, &mut s, FrameInput::default(), 245.0);
    assert_eq!(g.hunger_view().bar, 20, "静止不动不再被动掉饱食");

    g.restore_hunger("standard 19");
    let hold = FrameInput {
        use_held: true,
        ..FrameInput::default()
    };
    run(&mut g, &mut s, hold, 1.0);
    assert!(g.hunger_view().eating > 0.4, "吃到一半有进度");
    assert_eq!(s.inv.inv.count(berry), 3, "没吃完不扣");
    run(&mut g, &mut s, hold, 1.0);
    assert_eq!(s.inv.inv.count(berry), 2, "吃完扣一件");
    assert_eq!(g.hunger_view().bar, 20);
    run(&mut g, &mut s, hold, 3.0);
    assert_eq!(s.inv.inv.count(berry), 2, "吃饱了不再吃");
}

#[test]
fn low_bar_stops_regen_and_creative_never_hungers() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    settle(&mut g);
    let (items, _) = default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    g.restore_hunger("standard 17");
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    g.apply_damage(DamageSource::Turret, 6);
    let hurt = g.vitals_view().health;
    run(&mut g, &mut s, FrameInput::default(), 20.0);
    assert_eq!(g.vitals_view().health, hurt, "饱腹低于 18 不回复");

    g.restore_hunger("standard 18");
    run(&mut g, &mut s, FrameInput::default(), 20.0);
    assert!(g.vitals_view().health > hurt, "饱腹 >= 18 时回复");

    s.mode = Mode::Creative;
    g.restore_hunger("standard 3");
    run(&mut g, &mut s, FrameInput::default(), 600.0);
    assert_eq!(g.hunger_view().bar, 20, "创造模式不消耗，条保持满");
}

#[test]
fn state_round_trips_through_text() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    g.restore_hunger("strict 7");
    assert_eq!(g.hunger_text(), "standard 7");
    g.restore_hunger("nonsense");
    assert_eq!(g.hunger_text(), "standard 7");
    g.restore_hunger("relaxed 0");
    assert_eq!(g.hunger_text(), "standard 20");
}

#[test]
fn eating_slows_movement_and_restores_when_released() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    settle(&mut g);
    let (items, _) = default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let berry = items.id("berry").expect("有浆果");
    *inv.inv.slot_mut(0) = Some(ItemStack::new(berry, 3));
    g.restore_hunger("standard 10");
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let hold = FrameInput {
        use_held: true,
        ..FrameInput::default()
    };
    g.frame_with(&hold, 0.05, &mut s);
    // 进食第一帧置位 eating_ms > 0；下一帧移动前 gear_scale 乘以 EATING_SPEED_SCALE。
    g.frame_with(&hold, 0.05, &mut s);
    assert!(g.hunger_view().eating > 0.0);
    assert!(
        (g.player().cfg.gear_scale - 0.35).abs() < 1e-4,
        "进食中速度倍率应降为 0.35，实际 {}",
        g.player().cfg.gear_scale
    );
    // 松手后恢复正常速度倍率。
    g.frame_with(&FrameInput::default(), 0.05, &mut s);
    g.frame_with(&FrameInput::default(), 0.05, &mut s);
    assert_eq!(g.hunger_view().eating, 0.0);
    assert!((g.player().cfg.gear_scale - 1.0).abs() < 1e-4);
}

#[test]
fn low_food_and_starvation_emit_notices_and_block_sprint() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    settle(&mut g);
    let (items, _) = default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    g.restore_hunger("standard 6");
    let sprint = FrameInput {
        sprint_pressed: true,
        ..FrameInput::default()
    };
    let out = g.frame_with(&sprint, 0.05, &mut s);
    assert!(!g.player().body.sprinting, "低饱食禁止疾跑");
    assert!(
        out.notices.iter().any(|n| n.contains("无法疾跑")),
        "应提示低饱食无法疾跑: {:?}",
        out.notices
    );

    g.restore_hunger("standard 0");
    let out = g.frame_with(&FrameInput::default(), 0.05, &mut s);
    assert!(
        out.notices.iter().any(|n| n.contains("极度饥饿")),
        "应提示极度饥饿: {:?}",
        out.notices
    );
}
