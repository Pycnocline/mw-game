//! 开门、睡觉与死亡遗物经 `run_life` 的验收。期望值由测试自己按规则推导，不取自被测实现的输出。
#[allow(dead_code)]
mod common;
#[allow(dead_code)]
mod life_kit;
use glam::Vec3;
use life_kit::{aim_at, bag, click, sandbox, settle};
use mw_items::{ItemStack, PlayerInv};
use mw_play::{DamageSource, DoorIds, Mode, Survival, TimeOfDay};
use mw_player::FrameInput;
use mw_world::{BlockPos, BlockRegistry};

#[test]
fn one_click_toggles_both_door_halves_exactly_once() {
    let mut g = sandbox(None, 7);
    settle(&mut g);
    let (items, mut inv) = bag();
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let ids = DoorIds::lookup(g.registry()).unwrap();
    let feet = g.player().body.pos;
    // 门立在玩家前方一格，下半格站在已加载的地面上。
    let lower = BlockPos::new(
        feet.x.floor() as i32 + 2,
        feet.y.floor() as i32,
        feet.z.floor() as i32,
    );
    let upper = lower.offset([0, 1, 0]);
    let stone = g.registry().lookup("base:stone").unwrap();
    g.set_block(lower.offset([0, -1, 0]), stone).unwrap();
    g.set_block(lower, ids.lower_closed).unwrap();
    g.set_block(upper, ids.upper_closed).unwrap();
    aim_at(&mut g, lower);
    let out = g.frame_with(&click(), 0.016, &mut s);
    assert_eq!(g.block(lower), Some(ids.lower_open), "一次点击打开下半");
    assert_eq!(g.block(upper), Some(ids.upper_open), "一次点击打开上半");
    assert!(out.target.is_some());
    // 不点击的帧不改门；再点一次（瞄上半格）两半一起关上。
    g.frame_with(&FrameInput::default(), 0.016, &mut s);
    assert_eq!(g.block(lower), Some(ids.lower_open));
    aim_at(&mut g, upper);
    g.frame_with(&click(), 0.016, &mut s);
    assert_eq!(g.block(lower), Some(ids.lower_closed));
    assert_eq!(g.block(upper), Some(ids.upper_closed));
}

#[test]
fn sleeping_binds_the_bed_and_skips_the_night_only_when_it_is_night() {
    let mut g = sandbox(None, 7);
    settle(&mut g);
    let (items, mut inv) = bag();
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let feet = g.player().body.pos;
    let bed = BlockPos::new(
        feet.x.floor() as i32 + 2,
        feet.y.floor() as i32,
        feet.z.floor() as i32,
    );
    let stone = g.registry().lookup("base:stone").unwrap();
    let bed_id = g.registry().lookup("base:bed").unwrap();
    g.set_block(bed.offset([0, -1, 0]), stone).unwrap();
    g.set_block(bed, bed_id).unwrap();
    g.set_time_of_day(TimeOfDay::Noon);
    aim_at(&mut g, bed);
    let noon = g.environment_view().phase_ms;
    let day = g.frame_with(&click(), 0.016, &mut s);
    assert_eq!(g.respawn_bed(), Some(bed), "白天也绑定重生点");
    assert_eq!(
        g.respawn_override(),
        Some(Vec3::new(
            bed.x as f32 + 0.5,
            bed.y as f32 + 1.0,
            bed.z as f32 + 0.5
        )),
        "重生在床顶中心"
    );
    assert!(day.notices.iter().any(|n| n.contains("绑定床铺重生点")));
    assert!(
        g.environment_view().phase_ms.abs_diff(noon) < 100,
        "白天不跳夜"
    );

    g.set_time_of_day(TimeOfDay::Midnight);
    let sim = g.base_snapshot().now_ms;
    let night = g.frame_with(&click(), 0.016, &mut s);
    assert!(night.notices.iter().any(|n| n.contains("已入睡至黎明")));
    let view = g.environment_view();
    assert!(view.phase_ms < view.day_length_ms / 2, "跳到日出附近");
    assert_eq!(g.base_snapshot().now_ms, sim + 16, "睡觉不改权威时钟");
    for _ in 0..3 {
        g.frame_with(&Default::default(), 0.016, &mut s);
    }
    let later = g.environment_view();
    assert!(
        later.phase_ms < later.day_length_ms / 2,
        "跳夜写进权威环境，之后的帧推进不会退回午夜"
    );
}

/// 一个背包：主背包第 0 格 40 块石头，第 1 格 5 个浆果。
fn loaded_bag() -> (mw_items::ItemRegistry, PlayerInv) {
    let (items, mut inv) = bag();
    let stone = items.id("stone").unwrap();
    let berry = items.id("berry").unwrap();
    *inv.inv.slot_mut(0) = Some(ItemStack::new(stone, 40));
    *inv.inv.slot_mut(1) = Some(ItemStack::new(berry, 5));
    (items, inv)
}

#[test]
fn death_places_exactly_one_relic_with_exact_contents_and_repeats_are_noops() {
    let mut g = sandbox(None, 7);
    settle(&mut g);
    let (items, mut inv) = loaded_bag();
    let (stone, berry) = (items.id("stone").unwrap(), items.id("berry").unwrap());
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    g.apply_damage(DamageSource::Command, 999);
    // 同一死亡序号的重复致死请求不产生第二次死亡。
    assert!(g.apply_damage(DamageSource::Command, 999).is_none());
    let out = g.frame_with(&FrameInput::default(), 0.016, &mut s);
    let death = out.died.expect("本帧死亡");
    let relic = death.relic.expect("放了遗物箱");
    let contents: Vec<_> = g
        .chest_at(relic)
        .unwrap()
        .read()
        .unwrap()
        .slots()
        .iter()
        .flatten()
        .map(|s| (s.item, s.count))
        .collect();
    let mut contents = contents;
    contents.sort_by_key(|(item, _)| item.0);
    let mut want = vec![(stone, 40), (berry, 5)];
    want.sort_by_key(|(item, _)| item.0);
    assert_eq!(contents, want, "40 石头与 5 浆果原样入箱");
    assert!(s.inv.inv.slots().iter().all(Option::is_none));
    assert_eq!(g.chests().len(), 1);
    // 死着再过很多帧：不再放箱、不再报死亡、箱子不变。
    for _ in 0..30 {
        assert!(g
            .frame_with(&FrameInput::default(), 0.05, &mut s)
            .died
            .is_none());
    }
    assert_eq!(g.chests().len(), 1);
    assert_eq!(g.chest_at(relic).unwrap().read().unwrap().total(), 45);
    // 重生后满血，下一次死亡才有新的遗物箱。
    assert!(g.respawn());
    assert_eq!(g.vitals_view().health, g.vitals_view().max_health);
    *s.inv.inv.slot_mut(0) = Some(ItemStack::new(stone, 3));
    g.apply_damage(DamageSource::Command, 999);
    let second = g
        .frame_with(&FrameInput::default(), 0.016, &mut s)
        .died
        .unwrap();
    assert_ne!(second.relic.unwrap(), relic, "新死亡放新箱");
    assert_eq!(g.chests().len(), 2);
}

#[test]
fn creative_death_places_no_relic_and_keeps_the_bag() {
    let mut g = sandbox(None, 7);
    settle(&mut g);
    let (items, mut inv) = loaded_bag();
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Creative,
    };
    g.frame_with(&FrameInput::default(), 0.016, &mut s);
    g.apply_damage(DamageSource::Command, 999);
    let death = g
        .frame_with(&FrameInput::default(), 0.016, &mut s)
        .died
        .expect("命令致死在创造里仍生效");
    assert!(death.relic.is_none());
    assert_eq!(g.chests().len(), 0);
    assert_eq!(s.inv.inv.count(items.id("stone").unwrap()), 40);
}
