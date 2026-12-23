use mw_vitals::*;

fn run(v: &mut Vitals, env: &Surroundings, ms: u32) -> Vec<Hit> {
    (0..ms / 50).flat_map(|_| v.tick(env, 50)).collect()
}

#[test]
fn fast_and_normal_regen_intervals_and_healed_count() {
    let mut v = Vitals::default();
    v.apply_damage(DamageSource::Mob(1), 6); // 14 HP
    let fast = Surroundings {
        regen: true,
        fast_regen: true,
        ..Default::default()
    };
    let (_, h1) = v.tick_with_heal(&fast, 3_950);
    assert_eq!(h1, 0, "受伤后前 4 s 延迟回血");
    let (_, h1b) = v.tick_with_heal(&fast, 50);
    assert_eq!(h1b, 0, "满 4 s 才开始计时");
    let (_, h2) = v.tick_with_heal(&fast, 500);
    assert_eq!((h2, v.health()), (1, 15));
    let (_, h3) = v.tick_with_heal(&fast, 1_500);
    assert_eq!((h3, v.health()), (3, 18));

    let normal = Surroundings {
        regen: true,
        fast_regen: false,
        ..Default::default()
    };
    // 前面 `since_hurt_ms == 4000` 那一步已累积 50 ms 进 `regen_ms`，所以还差 3_950 ms。
    let (_, h4) = v.tick_with_heal(&normal, 3_949);
    assert_eq!((h4, v.health()), (0, 18));
    let (_, h5) = v.tick_with_heal(&normal, 1);
    assert_eq!((h5, v.health()), (1, 19));

    let stopped = Surroundings {
        regen: false,
        ..Default::default()
    };
    let (_, h6) = v.tick_with_heal(&stopped, 20_000);
    assert_eq!((h6, v.health()), (0, 19));
}

#[test]
fn starvation_ticks_every_4s_and_respects_floor() {
    let mut safe = Vitals::default();
    safe.restore("3 15000");
    let starve = Surroundings {
        starving: true,
        ..Default::default()
    };
    let hits = run(&mut safe, &starve, 20_000);
    assert_eq!(hits.len(), 2, "3 -> 2 -> 1，停在 starve_floor = 1");
    assert_eq!(hits[0].source, DamageSource::Starvation);
    assert_eq!((safe.health(), safe.is_dead()), (1, false));

    let mut lethal = Vitals::new(VitalsConfig {
        starve_floor: 0,
        ..Default::default()
    });
    lethal.restore("2 15000");
    let hits = run(&mut lethal, &starve, 8_000);
    assert_eq!(hits.len(), 2);
    assert!(hits[1].died);
    assert_eq!((lethal.health(), lethal.is_dead()), (0, true));
}

#[test]
fn breath_override_extends_air_pool_and_clamps_when_removed() {
    let mut v = Vitals::default();
    let gear_air = Surroundings {
        head_in_water: false,
        max_air_ms: 45_000,
        ..Default::default()
    };
    v.tick(&gear_air, 10_000);
    assert_eq!(v.air_ms(), 45_000);

    let gear_dive = Surroundings {
        head_in_water: true,
        max_air_ms: 45_000,
        ..Default::default()
    };
    assert!(run(&mut v, &gear_dive, 30_000).is_empty());
    assert_eq!(v.air_ms(), 15_000);
    assert!(run(&mut v, &gear_dive, 15_000).is_empty());
    assert_eq!(v.air_ms(), 0);
    assert!(!run(&mut v, &gear_dive, 1_000).is_empty());

    // 卸下呼吸装备后上限回到默认 15_000 ms。
    v.restore("20 45000");
    assert_eq!(v.air_ms(), 45_000);
    let plain = Surroundings::default();
    v.tick(&plain, 50);
    assert_eq!(v.air_ms(), 15_000);
}
