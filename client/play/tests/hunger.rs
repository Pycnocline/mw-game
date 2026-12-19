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
fn bar_falls_with_time_and_berries_refill_it() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    settle(&mut g);
    assert!(!g.set_diet(Intensity::Standard, false), "调高要 force");
    assert!(g.set_diet(Intensity::Standard, true));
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
    assert_eq!(g.hunger_view().bar, 19, "标准强度 4 分钟掉 1 点");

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
fn empty_bar_stops_regen_and_creative_never_hungers() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    settle(&mut g);
    let (items, _) = default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    g.restore_hunger("strict 0");
    assert_eq!(g.diet(), Intensity::Strict);
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    g.apply_damage(DamageSource::Turret, 6);
    let hurt = g.vitals_view().health;
    run(&mut g, &mut s, FrameInput::default(), 20.0);
    assert_eq!(g.vitals_view().health, hurt, "饱腹为 0 不回复，也不会饿死");

    g.restore_hunger("strict 5");
    run(&mut g, &mut s, FrameInput::default(), 20.0);
    assert!(g.vitals_view().health > hurt, "有饱腹时慢慢回复");

    s.mode = Mode::Creative;
    g.restore_hunger("standard 3");
    run(&mut g, &mut s, FrameInput::default(), 600.0);
    assert_eq!(g.hunger_view().bar, 20, "创造模式不消耗，条保持满");
}

#[test]
fn state_round_trips_through_text() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    g.restore_hunger("strict 7");
    assert_eq!(g.hunger_text(), "strict 7");
    g.restore_hunger("nonsense");
    assert_eq!(g.hunger_text(), "strict 7");
}
