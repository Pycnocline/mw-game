use mw_vitals::*;

fn run(v: &mut Vitals, env: &Surroundings, ms: u32) -> Vec<Hit> {
    (0..ms / 50).flat_map(|_| v.tick(env, 50)).collect()
}

fn total(hits: &[Hit], src: DamageSource) -> u32 {
    hits.iter()
        .filter(|h| h.source == src)
        .map(|h| h.amount)
        .sum()
}

#[test]
fn fall_damage_starts_above_three_blocks_and_rounds_up() {
    let c = VitalsConfig::default();
    assert_eq!(fall_damage(&c, 3.0), 0);
    assert_eq!(fall_damage(&c, 3.01), 1);
    assert_eq!(fall_damage(&c, 5.0), 2);
    assert_eq!(fall_damage(&c, f32::NAN), 0);
    let mut v = Vitals::default();
    assert_eq!(v.land(2.0), None);
    assert_eq!(v.land(8.0).unwrap().amount, 5);
    assert_eq!(v.health(), 15);
    let mut v = Vitals::default();
    assert!(v.land(30.0).unwrap().died && v.is_dead());
}

#[test]
fn invulnerability_window_blocks_rapid_hits_but_not_commands() {
    let mut v = Vitals::default();
    assert!(v.apply_damage(DamageSource::Mob(1), 3).is_some());
    assert!(
        v.apply_damage(DamageSource::Mob(1), 3).is_none(),
        "无敌时间内"
    );
    v.tick(&Surroundings::default(), 500);
    assert!(v.apply_damage(DamageSource::Mob(1), 3).is_some());
    assert_eq!(v.health(), 14);
    assert!(
        v.apply_damage(DamageSource::Command, 4).is_some(),
        "命令无视无敌时间"
    );
}

#[test]
fn creative_is_immune_except_to_the_kill_command() {
    let mut v = Vitals::default();
    v.set_invulnerable(true);
    assert!(v.apply_damage(DamageSource::Lava, 4).is_none());
    assert!(v.land(50.0).is_none());
    let lava = Surroundings {
        in_lava: true,
        ..Default::default()
    };
    assert!(run(&mut v, &lava, 2000).is_empty());
    assert!(!v.burning());
    assert!(v.apply_damage(DamageSource::Command, 99).unwrap().died);
}

#[test]
fn drowning_uses_air_then_hurts_every_second_and_air_refills_fast() {
    let mut v = Vitals::default();
    let under = Surroundings {
        head_in_water: true,
        ..Default::default()
    };
    let hits = run(&mut v, &under, 14_000);
    assert!(
        hits.is_empty() && v.air_ms() > 0,
        "15 秒氧气，14 秒内不受伤"
    );
    let hits = run(&mut v, &under, 4_000);
    assert_eq!(v.air_ms(), 0);
    assert_eq!(
        total(&hits, DamageSource::Drowning),
        6,
        "气尽后每秒 2 点，3 次共 6 点"
    );
    let air = Surroundings {
        regen: false,
        ..Default::default()
    };
    run(&mut v, &air, 4_000);
    assert_eq!(v.air_ms(), 15_000, "出水后 4 倍速恢复");
}

#[test]
fn lava_hurts_immediately_then_every_half_second_and_sets_fire() {
    let mut v = Vitals::default();
    let lava = Surroundings {
        in_lava: true,
        ..Default::default()
    };
    let first = v.tick(&lava, 50);
    assert_eq!(first[0].source, DamageSource::Lava, "接触的第一刻就受伤");
    assert!(v.burning());
    let more = run(&mut v, &lava, 950);
    assert_eq!(total(&more, DamageSource::Lava), 4, "再过 0.95 秒又一次");
    let out = Surroundings::default();
    let burn = run(&mut v, &out, 3_000);
    assert!(total(&burn, DamageSource::Fire) >= 2, "离开熔岩还会烧");
    let water = Surroundings {
        in_water: true,
        ..Default::default()
    };
    v.tick(&water, 50);
    assert!(!v.burning(), "入水灭火");
}

#[test]
fn suffocation_and_void_hurt_on_their_own_clocks() {
    let mut v = Vitals::default();
    let stuck = Surroundings {
        head_in_solid: true,
        ..Default::default()
    };
    assert_eq!(
        total(&run(&mut v, &stuck, 2_000), DamageSource::Suffocation),
        4
    );
    let mut v = Vitals::default();
    let void = Surroundings {
        below_void: true,
        ..Default::default()
    };
    let hits = run(&mut v, &void, 3_000);
    assert!(hits.last().is_some_and(|h| h.died), "虚空里几秒就死");
}

#[test]
fn environment_cannot_kill_when_configured_but_mobs_can() {
    let cfg = VitalsConfig {
        env_can_kill: false,
        ..Default::default()
    };
    let mut v = Vitals::new(cfg);
    v.apply_damage(DamageSource::Fall, 50);
    assert_eq!(v.health(), 1);
    assert!(!v.is_dead());
    v.tick(&Surroundings::default(), 600);
    assert!(v.apply_damage(DamageSource::Mob(2), 5).unwrap().died);
}

#[test]
fn regen_waits_then_heals_and_stops_without_permission() {
    let mut v = Vitals::default();
    v.apply_damage(DamageSource::Mob(1), 10);
    let ok = Surroundings {
        regen: true,
        ..Default::default()
    };
    run(&mut v, &ok, 3_000);
    assert_eq!(v.health(), 10, "受伤后 4 秒才开始回复");
    run(&mut v, &ok, 5_000);
    assert_eq!(v.health(), 11, "常规回血每 4 秒 1 点");
    let no = Surroundings::default();
    run(&mut v, &no, 10_000);
    assert_eq!(v.health(), 11, "饱腹为 0 时宿主不给回复许可");
}

#[test]
fn death_is_final_until_respawn_and_save_text_round_trips() {
    let mut v = Vitals::default();
    v.apply_damage(DamageSource::Explosion, 99);
    assert!(v.is_dead() && v.heal(5) == 0 && v.apply_damage(DamageSource::Other, 1).is_none());
    assert!(v
        .tick(
            &Surroundings {
                in_lava: true,
                ..Default::default()
            },
            1000
        )
        .is_empty());
    v.respawn();
    assert!(!v.is_dead() && v.health() == 20 && v.air_ms() == 15_000);
    // 刚重生有几秒不受伤，等它过去再挨打。
    v.tick(&Surroundings::default(), 5_000);
    v.apply_damage(DamageSource::Mob(0), 7);
    let text = v.to_text();
    let mut w = Vitals::default();
    w.restore(&text);
    assert_eq!(w.health(), 13);
    w.restore("0 0");
    assert_eq!(w.health(), 13, "存档里是 0 血就忽略");
    w.restore("garbage");
    assert_eq!(w.health(), 13);
    assert_eq!(DamageSource::Void.cause(), "掉出了世界");
}

#[test]
fn long_land_interval_refills_air_without_wrapping() {
    let mut v = Vitals::default();
    v.restore("20 1");
    assert!(v.tick(&Surroundings::default(), u32::MAX).is_empty());
    assert_eq!(v.air_ms(), VitalsConfig::default().max_air_ms);
}

#[test]
fn a_full_timer_plus_the_longest_interval_keeps_the_exact_remainder() {
    let mut v = Vitals::new(VitalsConfig {
        suffocate_interval_ms: 10,
        invuln_ms: 0,
        ..Default::default()
    });
    let env = Surroundings {
        head_in_solid: true,
        ..Default::default()
    };
    v.set_invulnerable(true);
    assert!(v.tick(&env, u32::MAX).is_empty());
    v.set_invulnerable(false);
    // (10 + 4_294_967_295) % 10 == 5，接下来还有 5 毫秒。
    assert!(v.tick(&env, 4).is_empty());
    assert_eq!(v.tick(&env, 1).len(), 1);
    assert_eq!(v.tick(&env, 20).len(), 2);
}

#[test]
fn long_regeneration_includes_the_partial_interval_and_caps_at_max_health() {
    let mut v = Vitals::new(VitalsConfig {
        max_health: u32::MAX,
        regen_delay_ms: 0,
        regen_interval_ms: 10,
        ..Default::default()
    });
    let env = Surroundings {
        regen: true,
        ..Default::default()
    };
    v.restore("1 1");
    v.tick(&env, 9);
    v.tick(&env, u32::MAX);
    assert_eq!(v.health(), 1 + 429_496_730);
    v.tick(&env, 6);
    assert_eq!(v.health(), 2 + 429_496_730);

    let mut limited = Vitals::new(VitalsConfig {
        regen_interval_ms: 0,
        ..Default::default()
    });
    limited.restore("1 1");
    limited.tick(&env, u32::MAX);
    assert_eq!(limited.health(), limited.max_health());
}

#[test]
fn a_fresh_respawn_is_safe_for_five_seconds() {
    let mut v = Vitals::new(VitalsConfig::default());
    v.apply_damage(DamageSource::Fall, 99);
    assert!(v.is_dead());
    v.respawn();
    assert!(v.apply_damage(DamageSource::Mob(1), 2).is_none());
    v.tick(&Surroundings::default(), 4_999);
    assert!(v.apply_damage(DamageSource::Mob(1), 2).is_none());
    v.tick(&Surroundings::default(), 1);
    assert!(v.apply_damage(DamageSource::Mob(1), 2).is_some());
}

#[test]
fn damage_source_armor_bypass_classification() {
    for src in [
        DamageSource::Mob(1),
        DamageSource::Turret,
        DamageSource::Explosion,
        DamageSource::Fire,
        DamageSource::Lava,
        DamageSource::Other,
    ] {
        assert!(!src.bypasses_armor(), "{src:?} 应受护甲减伤");
    }
    for src in [
        DamageSource::Fall,
        DamageSource::Drowning,
        DamageSource::Suffocation,
        DamageSource::Void,
        DamageSource::Command,
        DamageSource::Starvation,
    ] {
        assert!(src.bypasses_armor(), "{src:?} 应穿透护甲");
    }
}
