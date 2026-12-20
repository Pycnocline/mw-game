//! 饮食域契约：拆分确定性、进食与既有 API 一致、创造豁免、过期修订、差量编码。

use mw_mod_diet::{
    commit, import_legacy, DietDomain, DietRead, DietStage, Diets, FoodInfo, Intensity, Intent, Op,
    PlayerDiet,
};
use mw_runtime::action::{Domain, Reject, ResKey, Stage};

fn world(level: Intensity) -> Diets {
    let mut d = Diets::new();
    d.insert(1, PlayerDiet::new(level));
    d.set_food(
        "apple",
        FoodInfo {
            satiety: 4,
            groups: vec!["produce".into(), "bogus".into()],
        },
    );
    d
}

fn intent(op: Op) -> Intent {
    Intent {
        player: 1,
        expect_rev: None,
        op,
    }
}

/// 核对并立即提交一个意图。
fn run(d: &mut Diets, op: Op) -> Result<(), Reject> {
    let view: &dyn DietRead = d;
    let checked = DietDomain::check(view, &intent(op))?;
    let mut stage = DietStage::default();
    DietDomain::apply(view, &mut stage, &checked.plan)?;
    assert!(checked.ledger.0.is_empty(), "饮食域账为空");
    commit(d, stage, 0);
    Ok(())
}

fn elapse(ms: u64) -> Op {
    Op::Elapse {
        dt_ms: ms,
        sprinting: false,
    }
}

#[test]
fn elapse_is_split_invariant() {
    let mut whole = world(Intensity::Strict);
    run(&mut whole, elapse(900_000)).unwrap();
    for parts in [vec![1, 899_999], vec![300_000; 3], vec![7; 1]] {
        let mut split = world(Intensity::Strict);
        let mut sum = 0;
        for p in &parts {
            run(&mut split, elapse(*p)).unwrap();
            sum += p;
        }
        run(&mut split, elapse(900_000 - sum)).unwrap();
        assert_eq!(split.get(1), whole.get(1), "拆分 {parts:?}");
    }
    assert!(whole.get(1).unwrap().bar() < PlayerDiet::new(Intensity::Strict).bar());
}

#[test]
fn eat_matches_player_diet_api() {
    let mut d = world(Intensity::Standard);
    run(&mut d, elapse(2_000_000)).unwrap();
    let mut direct = d.get(1).unwrap().clone();
    assert!(direct.bar() < PlayerDiet::new(Intensity::Standard).bar());
    let groups = [mw_mod_diet::Category::Produce];
    assert!(direct.eat("apple", 4, &groups));
    run(
        &mut d,
        Op::Eat {
            food: ResKey::plain("apple"),
        },
    )
    .unwrap();
    assert_eq!(d.get(1), Some(&direct));
    assert_eq!(d.rev(1), 2);
    // 非食物与已饱均拒绝，状态不变。
    let before = d.get(1).cloned();
    assert!(run(
        &mut d,
        Op::Eat {
            food: ResKey::plain("stone")
        }
    )
    .is_err());
    run(&mut d, Op::Refill).unwrap();
    assert!(run(
        &mut d,
        Op::Eat {
            food: ResKey::plain("apple")
        }
    )
    .is_err());
    assert_ne!(d.get(1), before.as_ref());
    assert_eq!(
        d.get(1).unwrap().bar(),
        PlayerDiet::new(Intensity::Standard).bar()
    );
}

#[test]
fn creative_is_exempt_and_limits_only() {
    let mut d = world(Intensity::Strict);
    d.set_creative(1, true);
    let c = DietDomain::check(&d as &dyn DietRead, &intent(elapse(5_000_000))).unwrap();
    assert!(c.writes.is_empty());
    run(&mut d, elapse(5_000_000)).unwrap();
    assert_eq!(d.rev(1), 0);
    assert_eq!(d.get(1), Some(&PlayerDiet::new(Intensity::Strict)));
    assert!(run(
        &mut d,
        Op::Eat {
            food: ResKey::plain("apple")
        }
    )
    .is_err());
    // 生存下耗尽后限制疾跑，创造下无限制。
    d.set_creative(1, false);
    run(&mut d, elapse(50_000_000)).unwrap();
    let l = d.limits(1).unwrap();
    assert!(l.sprint_blocked && !l.regen_allowed);
    d.set_creative(1, true);
    let l = d.limits(1).unwrap();
    assert!(!l.sprint_blocked && l.regen_allowed);
}

#[test]
fn stale_pin_and_missing_player() {
    let mut d = world(Intensity::Standard);
    run(&mut d, elapse(10)).unwrap();
    let mut i = intent(Op::Refill);
    i.expect_rev = Some(0);
    let err = DietDomain::check(&d as &dyn DietRead, &i).unwrap_err();
    assert!(matches!(
        err,
        Reject::Stale {
            expected: 0,
            actual: 1,
            ..
        }
    ));
    i.expect_rev = Some(1);
    let ok = DietDomain::check(&d as &dyn DietRead, &i).unwrap();
    assert_eq!(ok.writes, ok.reads);
    i.player = 9;
    assert_eq!(
        DietDomain::check(&d as &dyn DietRead, &i).unwrap_err(),
        Reject::Missing
    );
}

#[test]
fn stage_codec_roundtrip_and_errors() {
    let mut d = world(Intensity::Strict);
    d.insert(2, PlayerDiet::new(Intensity::Relaxed));
    let view: &dyn DietRead = &d;
    let mut stage = DietStage::default();
    for (p, op) in [(2, Op::Refill), (1, elapse(500_000))] {
        let i = Intent {
            player: p,
            expect_rev: None,
            op,
        };
        let c = DietDomain::check(view, &i).unwrap();
        DietDomain::apply(view, &mut stage, &c.plan).unwrap();
    }
    assert!(!stage.is_empty());
    let bytes = stage.encode();
    assert_eq!(DietStage::decode(&bytes).unwrap(), stage);
    assert_eq!(DietStage::decode(&bytes).unwrap().encode(), bytes);
    assert!(DietStage::decode(&[]).is_err());
    assert!(DietStage::decode(&bytes[..bytes.len() - 1]).is_err());
    let mut extra = bytes.clone();
    extra.push(0);
    assert!(DietStage::decode(&extra).is_err());
    let mut bad = bytes;
    bad[0] = 9;
    assert!(DietStage::decode(&bad).is_err());
    assert!(DietStage::default().is_empty());
}

#[test]
fn legacy_import_parses_and_rejects() {
    let two = import_legacy("standard 7\n").unwrap();
    assert_eq!(two.bar(), 7.min(two.level().preset().bar_max.unwrap()));
    let full = PlayerDiet::new(Intensity::Strict);
    assert_eq!(import_legacy(&full.text()).unwrap(), full);
    assert!(import_legacy("nonsense 3").is_err());
    assert!(import_legacy("").is_err());
}
