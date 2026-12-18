mod common;
use common::{draw, rule, Catalog};
use mw_steward::*;

const DAY: u64 = 86_400_000;

fn stock(amount: u64) -> Observation {
    Observation::Stock {
        item: "gear".into(),
        amount,
    }
}

fn fired(e: &mut Engine, t: u64) -> Vec<u32> {
    e.step(t).fires.into_iter().map(|f| f.rule).collect()
}

#[test]
fn cooldown_budget_single_skip_and_new_day() {
    let mut e = Engine::new(vec![rule(1, "gear", "gear")]);
    e.observe(1, stock(99));
    assert_eq!(fired(&mut e, 0), [1]);
    assert_eq!(e.step(30_000), StepOut::default());
    assert_eq!(fired(&mut e, 60_000), [1]);
    assert_eq!(fired(&mut e, 120_000), [1]);
    assert_eq!(
        e.step(180_000),
        StepOut {
            fires: vec![],
            skipped: vec![(1, Skip::BudgetExhausted)]
        }
    );
    assert_eq!(e.step(240_000), StepOut::default());
    e.observe(1, stock(120));
    assert_eq!(e.step(300_000), StepOut::default());
    e.observe(1, stock(90));
    assert_eq!(fired(&mut e, DAY), [1]);
    assert_eq!(e.step(0), StepOut::default());
    assert_eq!(e.step(DAY), StepOut::default());
}

#[test]
fn owner_pause_resume_preserves_cooldown_across_day_boundary() {
    let r = rule(1, "gear", "gear");
    let mut e = Engine::new(vec![
        r.clone(),
        Rule {
            id: 2,
            owner: 20,
            ..r.clone()
        },
        Rule {
            id: 3,
            enabled: false,
            ..r
        },
    ]);
    e.observe(1, stock(1));
    assert_eq!(fired(&mut e, DAY - 70_000), [1, 2]);
    e.pause_owner(10);
    assert_eq!(fired(&mut e, DAY - 10_000), [2]);
    e.resume_owner(10);
    assert_eq!(fired(&mut e, DAY), [1]);
    e.pause_owner(10);
    e.resume_owner(10);
    assert!(fired(&mut e, DAY + 49_999).is_empty());
    assert_eq!(fired(&mut e, DAY + 50_000), [2]);
    assert_eq!(fired(&mut e, DAY + 60_000), [1]);
}

#[test]
fn ordered_fires_preserve_action_order_owner_and_base() {
    let mut a = rule(8, "gear", "gear");
    a.then.extend([
        Action::SetMachineEnabled {
            machine: 2,
            enabled: false,
        },
        Action::Notify,
    ]);
    let mut b = rule(2, "gear", "gear");
    b.base = 3;
    b.owner = 20;
    let fire = |r: Rule| Fire {
        rule: r.id,
        base: r.base,
        owner: r.owner,
        actions: r.then,
    };
    let mut e = Engine::try_new(vec![a.clone(), b.clone()], &Catalog).unwrap();
    e.observe(1, stock(0));
    e.observe(3, stock(0));
    assert_eq!(e.step(10).fires, [fire(b), fire(a)]);
}

#[test]
fn all_conditions_use_latest_observation_and_exact_subject() {
    let conditions = [
        Cond::StockBelow {
            item: "gear".into(),
            n: 100,
        },
        Cond::StockAbove {
            item: "gear".into(),
            n: 100,
        },
        Cond::PowerLost,
        Cond::Starved { machine: 5 },
        Cond::StoreFull { item: "ore".into() },
        Cond::OrderLate { order: 3 },
    ];
    let mut e = Engine::new(
        conditions
            .into_iter()
            .enumerate()
            .map(|(i, when)| Rule {
                when,
                then: vec![Action::Notify],
                ..rule(i as u32, "gear", "gear")
            })
            .collect(),
    );
    e.observe(2, stock(0));
    e.observe(2, Observation::Power { lost: true });
    assert!(fired(&mut e, 0).is_empty());
    e.observe(1, stock(100));
    e.observe(
        1,
        Observation::Starved {
            machine: 4,
            starved: true,
        },
    );
    e.observe(
        1,
        Observation::OrderLate {
            order: 4,
            late: true,
        },
    );
    assert!(fired(&mut e, 1).is_empty());
    e.observe(1, Observation::Power { lost: true });
    e.observe(
        1,
        Observation::Starved {
            machine: 5,
            starved: true,
        },
    );
    e.observe(
        1,
        Observation::OrderLate {
            order: 3,
            late: true,
        },
    );
    e.observe(
        1,
        Observation::StoreFull {
            item: "ore".into(),
            full: true,
        },
    );
    e.observe(1, stock(101));
    assert_eq!(fired(&mut e, 2), [1, 2, 3, 4, 5]);
    e.observe(1, Observation::Power { lost: false });
    e.observe(
        1,
        Observation::Starved {
            machine: 5,
            starved: false,
        },
    );
    e.observe(
        1,
        Observation::OrderLate {
            order: 3,
            late: false,
        },
    );
    e.observe(
        1,
        Observation::StoreFull {
            item: "ore".into(),
            full: false,
        },
    );
    e.observe(1, stock(0));
    assert_eq!(fired(&mut e, 60_002), [0]);
}

#[test]
fn resume_bytes_preserve_pause_observation_cooldown_and_skip_state() {
    let mut e = Engine::new(vec![rule(1, "gear", "gear")]);
    e.observe(1, stock(2));
    e.step(0);
    e.pause_owner(10);
    let mut other = Engine::decode_checked(&e.encode(), &Catalog).unwrap();
    assert_eq!(e, other);
    assert_eq!(other.step(60_000), StepOut::default());
    e.resume_owner(10);
    other.resume_owner(10);
    for t in [60_000, 61_000, 120_000, 180_000, 240_000, DAY, DAY + 1] {
        assert_eq!(e.step(t), other.step(t));
        assert_eq!(e.encode(), other.encode());
        other = Engine::decode(&other.encode()).unwrap();
    }
}

#[test]
fn invalid_or_incompatible_saves_are_rejected() {
    let mut e = Engine::new(vec![rule(1, "gear", "gear")]);
    e.observe(1, stock(3));
    e.step(0);
    let mut b = e.encode();
    for n in 0..b.len() {
        assert!(Engine::decode(&b[..n]).is_err());
    }
    let mut json: serde_json::Value = serde_json::from_slice(&b[1..]).unwrap();
    json["records"][0]["today"] = 4.into();
    let mut bad = vec![1];
    serde_json::to_writer(&mut bad, &json).unwrap();
    assert_eq!(Engine::decode(&bad), Err(RuleError::InvalidState));
    b[0] = 2;
    assert_eq!(Engine::decode(&b), Err(RuleError::InvalidState));
    let missing = Engine::new(vec![rule(1, "gear", "x")]).encode();
    assert_eq!(
        Engine::decode_checked(&missing, &Catalog),
        Err(RuleError::UnknownRecipe("x".into()))
    );
}

#[test]
fn random_observations_respect_every_daily_limit() {
    use std::collections::BTreeSet;
    let mut seed = 281;
    let mut rules = Vec::new();
    for i in 0..16 {
        let mut r = rule(i, "gear", "gear");
        r.daily_budget = 1 + draw(&mut seed, 8) as u32;
        r.cooldown_ms += draw(&mut seed, 250_000);
        rules.push(r);
    }
    let mut e = Engine::try_new(rules.clone(), &Catalog).unwrap();
    let mut now = 0;
    let mut last = [None; 16];
    let mut counts = [0; 16];
    let mut skipped = BTreeSet::new();
    for i in 0..10_000 {
        let t = now + draw(&mut seed, 200_000);
        if t / DAY != now / DAY {
            counts.fill(0);
        }
        now = t;
        let amount = draw(&mut seed, 200);
        e.observe(1, stock(amount));
        let out = e.step(now);
        for f in out.fires {
            assert!(amount < 100);
            let id = f.rule as usize;
            let r = &rules[id];
            if let Some(prev) = last[id] {
                assert!(now - prev >= r.cooldown_ms);
            }
            last[id] = Some(now);
            counts[id] += 1;
            assert!(counts[id] <= r.daily_budget);
        }
        for (id, _) in out.skipped {
            assert_eq!(counts[id as usize], rules[id as usize].daily_budget);
            assert!(skipped.insert((now / DAY, id)));
        }
        if i % 50 == 0 {
            e = Engine::decode(&e.encode()).unwrap();
        }
    }
    assert!(skipped.len() > 100);
}
