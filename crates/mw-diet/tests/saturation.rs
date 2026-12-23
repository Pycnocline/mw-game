//! 饱食度、饱和度与活动消耗核心规则测试（定点确定性与旧版存档迁移）。

use mw_diet::{
    default_saturation_milli, Activity, Category, ExhaustionRates, Hunger, Intensity, RegenMode,
    ZeroEffect, EXHAUSTION_STEP, INITIAL_SATURATION, MAX_FOOD, MAX_SATURATION, MILLI,
};

#[test]
fn eating_caps_bar_and_clamps_saturation_to_bar() {
    let mut h = Hunger::with_bar(10);
    assert_eq!(h.saturation, INITIAL_SATURATION);
    h.eat_food(4, 15 * MILLI);
    assert_eq!(h.bar, 14);
    assert_eq!(h.saturation, 14 * MILLI, "饱和度不得超过当前饱食度");
    h.eat_food(10, 10 * MILLI);
    assert_eq!(h.bar, MAX_FOOD);
    assert_eq!(h.saturation, MAX_SATURATION);
    assert_eq!(
        default_saturation_milli(5, &[Category::MeatEgg]),
        6 * MILLI,
        "肉蛋类默认饱和系数 1.2"
    );
    assert_eq!(
        default_saturation_milli(5, &[Category::Produce]),
        3 * MILLI,
        "蔬果类默认饱和系数 0.6"
    );
    assert_eq!(
        default_saturation_milli(5, &[]),
        4 * MILLI,
        "无类别默认饱和系数 0.8"
    );
}

#[test]
fn exhaustion_drains_saturation_before_bar_and_matches_rate_table() {
    let rates = ExhaustionRates::default();
    let mut h = Hunger::full();
    assert_eq!(h.bar, 20);
    assert_eq!(h.saturation, 5 * MILLI);
    assert_eq!(h.regen_mode(), RegenMode::Fast);

    // 疾跑 40 格 = 40_000 mm * 100 = 4_000_000 微点 = 恰好 1 次阈值，先扣饱和度。
    h.apply_activity(
        &Activity {
            sprint_mm: 40_000,
            ..Activity::default()
        },
        &rates,
    );
    assert_eq!((h.bar, h.saturation, h.exhaustion()), (20, 4 * MILLI, 0));

    // 再消耗 4 次阈值：饱和度归零，饱食度仍为 20，进入常规回血档。
    h.apply_activity(
        &Activity {
            sprint_jumps: 80, // 80 * 0.20 = 16.0 = 4 次阈值
            ..Activity::default()
        },
        &rates,
    );
    assert_eq!((h.bar, h.saturation, h.exhaustion()), (20, 0, 0));
    assert_eq!(h.regen_mode(), RegenMode::Normal);

    // 游泳 400 格 = 400_000 mm * 10 = 4_000_000 微点 -> 扣 1 点饱食度（19）。
    h.apply_activity(
        &Activity {
            swim_mm: 400_000,
            ..Activity::default()
        },
        &rates,
    );
    assert_eq!((h.bar, h.saturation, h.exhaustion()), (19, 0, 0));

    // 跳跃、破坏、攻击、受伤、回血按表累计。
    let combo = Activity {
        jumps: 20,          // 1.0
        blocks_broken: 200, // 1.0
        attacks: 10,        // 1.0
        damage_taken: 10,   // 1.0
        healed: 1,          // 6.0 -> 合计 10.0 = 2 次阈值 + 2.0 余量
        ..Activity::default()
    };
    assert_eq!(combo.cost_micro(&rates), 10_000_000);
    h.apply_activity(&combo, &rates);
    assert_eq!((h.bar, h.saturation, h.exhaustion()), (17, 0, 2_000_000));
    assert_eq!(h.regen_mode(), RegenMode::None);
    assert!(!h.sprint_blocked());
    assert_eq!(
        h.zero_effect(&Intensity::Standard.preset()),
        ZeroEffect::NoRegen
    );
    assert!(h.shaking(), "饱和度为 0 且正在消耗时抖动提示");

    // 降到 6 以下禁疾跑，归零进入饥饿状态。
    h.exert(11 * u64::from(EXHAUSTION_STEP));
    assert_eq!(h.bar, 6);
    assert!(h.sprint_blocked());
    assert_eq!(
        h.zero_effect(&Intensity::Standard.preset()),
        ZeroEffect::NoRegenNoSprint
    );
    h.exert(10 * u64::from(EXHAUSTION_STEP));
    assert_eq!((h.bar, h.saturation, h.exhaustion()), (0, 0, 0));
    assert!(h.starving());
}

#[test]
fn activity_exhaustion_is_deterministic_across_split_rates() {
    let rates = ExhaustionRates::default();
    let total_steps = 600u32;
    let mut one_shot = Hunger::full();
    one_shot.apply_activity(
        &Activity {
            sprint_mm: total_steps * 215,
            swim_mm: total_steps * 40,
            jumps: 12,
            sprint_jumps: 15,
            blocks_broken: 60,
            attacks: 8,
            damage_taken: 3,
            healed: 2,
            extra_micro: 12_000,
        },
        &rates,
    );

    // 20 Hz 拆步。
    let mut hz20 = Hunger::full();
    for i in 0..20 {
        hz20.apply_activity(
            &Activity {
                sprint_mm: (total_steps / 20) * 215,
                swim_mm: (total_steps / 20) * 40,
                jumps: u32::from(i < 12),
                sprint_jumps: u32::from(i < 15),
                blocks_broken: 3,
                attacks: u32::from(i < 8),
                damage_taken: u32::from(i < 3),
                healed: u32::from(i < 2),
                extra_micro: 600,
            },
            &rates,
        );
    }

    // 60 Hz 拆步。
    let mut hz60 = Hunger::full();
    for i in 0..60 {
        hz60.apply_activity(
            &Activity {
                sprint_mm: (total_steps / 60) * 215,
                swim_mm: (total_steps / 60) * 40,
                jumps: u32::from(i < 12),
                sprint_jumps: u32::from(i < 15),
                blocks_broken: 1,
                attacks: u32::from(i < 8),
                damage_taken: u32::from(i < 3),
                healed: u32::from(i < 2),
                extra_micro: 200,
            },
            &rates,
        );
    }
    assert_eq!(one_shot, hz20);
    assert_eq!(one_shot, hz60);
    assert_eq!(Hunger::decode(&one_shot.encode()), Ok(one_shot));
}

#[test]
fn decodes_legacy_v1_hunger_bytes_without_error() {
    let mut v1 = vec![1u8, 12];
    v1.extend(45_000u32.to_le_bytes());
    let decoded = Hunger::decode(&v1).expect("v1 hunger decodes");
    assert_eq!(decoded, Hunger::with_bar(12));
}
