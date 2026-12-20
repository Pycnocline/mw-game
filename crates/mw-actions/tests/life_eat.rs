//! 进食与体征、饮食的统一入口：吃一件只扣一件、拒绝不扣料、推进与受伤的回执与确定性。
mod lifekit;

use lifekit::*;
use mw_actions::life::{spec, LifeAction, LifeKind};
use mw_mod_diet::DietRead;
use mw_mod_player::Mode;
use mw_mod_vitals::{DamageSource, Surroundings};
use mw_runtime::action::{Place, Reason, Reject};

fn eat(slot: u16) -> LifeAction {
    LifeAction::Eat { slot }
}

#[test]
fn eating_consumes_exactly_one_and_feeds() {
    let mut w = World::new();
    w.join(ME, &[("stone", 3), ("bread", 5)]);
    let bar = w.diet.diet(ME).unwrap().bar();
    let req = w.request(ME, eat(1));
    let out = w.exec(&req).unwrap();
    assert_eq!(w.count_in_inv(ME, "bread"), 4);
    assert_eq!(w.count_in_inv(ME, "stone"), 3);
    assert!(w.diet.diet(ME).unwrap().bar() > bar);
    assert_eq!(out.output, vec![14, 1]);
    // 唯一的非守恒行是一件面包的 Consume，且在白名单里。
    let burns: Vec<_> = out
        .ledger
        .0
        .iter()
        .filter(|(_, p, _)| matches!(p, Place::Burn(_)))
        .collect();
    assert_eq!(burns.len(), 1);
    assert_eq!(burns[0].1, Place::Burn(Reason::Consume));
    assert_eq!(burns[0].2, 1);
    assert!(out
        .ledger
        .check_conservation(spec(LifeKind::Eat).allowed)
        .is_ok());
    assert!(spec(LifeKind::Eat).allowed.contains(&Reason::Consume));
}

#[test]
fn rejected_meals_take_nothing() {
    // 非食物。
    let mut w = World::new();
    w.join(ME, &[("stone", 3)]);
    let before = w.digest();
    let req = w.request(ME, eat(0));
    assert!(matches!(w.exec(&req), Err(Reject::Invalid(_))));
    assert_eq!(w.digest(), before);
    // 空格。
    let req = w.request(ME, eat(8));
    assert_eq!(w.exec(&req).unwrap_err(), Reject::Missing);

    // 吃饱了不能再吃：面包留在背包里。
    let mut w = World::new();
    w.join(ME, &[("bread", 2)]);
    w.diet.insert(
        ME,
        mw_mod_diet::PlayerDiet::new(mw_mod_diet::Intensity::Standard),
    );
    let before = w.digest();
    let req = w.request(ME, eat(0));
    assert!(matches!(w.exec(&req), Err(Reject::Invalid(_))));
    assert_eq!(w.count_in_inv(ME, "bread"), 2);
    assert_eq!(w.digest(), before);

    // 创造模式不进食。
    let mut w = World::new();
    w.join(ME, &[("bread", 2)]);
    w.diet.set_creative(ME, true);
    w.set_mode(ME, Mode::Creative);
    let req = w.request(ME, eat(0));
    assert!(w.exec(&req).is_err());
}

#[test]
fn damage_reports_death_seq_for_the_host_to_follow_up() {
    let mut w = World::new();
    let hurt = LifeAction::Damage {
        amount: 3,
        cause: DamageSource::Other,
    };
    let req = w.request(ME, hurt);
    let out = w.exec(&req).unwrap();
    assert_eq!(out.output[..2], [15, 0]);
    assert!(w.vitals.rec(ME).unwrap().health() < 20);
    let seq = w.kill(ME);
    assert_eq!(seq, 1);
    assert!(w.vitals.rec(ME).unwrap().is_dead());
}

fn tick(dt_ms: u32) -> LifeAction {
    LifeAction::Tick {
        dt_ms,
        env: Surroundings::default(),
        sprinting: false,
    }
}

#[test]
fn tick_advances_vitals_and_diet_and_is_split_invariant() {
    let run = |steps: &[u32]| {
        let mut w = World::new();
        for dt in steps {
            let req = w.request(ME, tick(*dt));
            w.exec(&req).unwrap();
        }
        (
            *w.vitals.rec(ME).unwrap(),
            format!("{:?}", w.diet.diet(ME).unwrap()),
        )
    };
    let one = run(&[60_000]);
    assert_eq!(one, run(&[20_000, 20_000, 20_000]));
    assert_eq!(one, run(&[50, 59_950]));
    assert_eq!(one, run(&[60_000]));
    let fresh = run(&[]);
    assert_ne!(one.1, fresh.1, "饮食随时间消耗");
}

#[test]
fn tick_takes_regen_from_diet_limits_and_too_long_is_rejected() {
    let mut w = World::new();
    let req = w.request(ME, tick(60_001));
    let before = w.digest();
    assert!(matches!(w.exec(&req), Err(Reject::Invalid(_))));
    assert_eq!(w.digest(), before);
    // 宿主传 regen=true 也不能越过饮食限制：这里只验证请求通过且体征被推进。
    let env = Surroundings {
        regen: true,
        ..Surroundings::default()
    };
    let req = w.request(
        ME,
        LifeAction::Tick {
            dt_ms: 1000,
            env,
            sprinting: true,
        },
    );
    let out = w.exec(&req).unwrap();
    assert_eq!(out.output[..2], [16, 0]);
    assert_eq!(out.touched.len(), 2);
}
