use mw_combat::*;

#[test]
fn block_cost_and_partial_hit_require_release() {
    let mut s = Shield::new(SHIELD_MAX);
    s.raise(0).unwrap();
    assert_eq!(s.move_speed_percent(), 50);
    assert_eq!(
        s.block(8, (0, 1), (0, 1), 0),
        BlockOutcome {
            blocked: 8,
            passed: 0,
            auto_lowered: false
        }
    );
    assert_eq!(s.value_at(0), 60);
    assert_eq!(
        s.block(12, (0, 1), (0, 1), 0),
        BlockOutcome {
            blocked: 12,
            passed: 0,
            auto_lowered: true
        }
    );
    assert_eq!(s.value_at(0), 0);
    assert_eq!(s.move_speed_percent(), 100);
    let mut small = Shield::new(10);
    small.raise(0).unwrap();
    assert_eq!(
        small.block(7, (1, 0), (2, 0), 10),
        BlockOutcome {
            blocked: 2,
            passed: 5,
            auto_lowered: true
        }
    );
    let mut small = Shield::decode(&small.encode()).unwrap();
    assert_eq!(small.raise(10), Err(RaiseError::NeedsRelease));
    small.lower(10);
    assert_eq!(small.raise(10), Err(RaiseError::Empty));
}
#[test]
fn inclusive_angle_and_integer_extremes() {
    let mut s = Shield::new(100);
    s.raise(0).unwrap();
    for dir in [(0, -1), (2, 1), (-2, 1), (0, 0)] {
        assert_eq!(s.block(10, (0, 1), dir, 0).passed, 10);
    }
    assert_eq!(s.value_at(0), 100);
    for dir in [(1, 1), (-1, 1)] {
        assert_eq!(s.block(1, (0, 1), dir, 0).blocked, 1);
    }
    let large = (i32::MIN, i32::MIN);
    assert_eq!(s.block(1, large, large, 0).blocked, 1);
    assert_eq!(s.block(1, large, (i32::MAX, i32::MIN), 0).blocked, 0);
}
#[test]
fn recovery_delay_persists_and_is_monotone() {
    let mut s = Shield::new(100);
    s.raise(0).unwrap();
    s.block(20, (1, 0), (1, 0), 0);
    let mut loaded = Shield::decode(&s.encode()).unwrap();
    assert_eq!(
        [1000, 2000, 4000, 5000, u64::MAX].map(|n| loaded.value_at(n)),
        [0, 25, 75, 100, 100]
    );
    assert_eq!(loaded.raise(2500), Err(RaiseError::NeedsRelease));
    for n in 0..6000 {
        assert!(loaded.value_at(n) <= loaded.value_at(n + 1));
    }
    loaded.lower(2500);
    s.lower(2500);
    for h in [&mut loaded, &mut s] {
        h.raise(3000).unwrap();
        assert_eq!(h.value_at(5000), 50);
        h.block(1, (1, 0), (1, 0), 5000);
    }
    assert_eq!(loaded, s);
}
#[test]
fn armor_only_receives_the_remainder() {
    struct ArmorThree;
    impl Armor for ArmorThree {
        fn reduce(&self, dmg: u32) -> u32 {
            dmg.saturating_sub(3)
        }
    }
    let mut s = Shield::new(10);
    s.raise(0).unwrap();
    assert_eq!(
        resolve(Some(&mut s), &ArmorThree, 7, (1, 0), (2, 0), 0),
        Resolved {
            blocked: 2,
            armor_reduced: 3,
            taken: 2
        }
    );
    for dmg in 0..100 {
        let mut s = Shield::new(53);
        s.raise(0).unwrap();
        let hit = resolve(Some(&mut s), &NoArmor, dmg, (0, 1), (1, 1), 0);
        assert_eq!(hit.taken, dmg - hit.blocked);
        assert_eq!(hit.armor_reduced, 0);
    }
}
#[test]
fn elites_use_exact_odds_and_cannot_regenerate_after_defeat() {
    for d in [60, 64, 65, 70] {
        let n = (0..10000).filter(|&j| elite_roll(true, d, j)).count();
        assert_eq!(n, if d > 64 { 200 } else { 0 });
        assert!(!(0..10000).any(|j| elite_roll(false, d, j)));
    }
    let e = Elite {
        affixes: vec![Affix::Sturdy, Affix::Regen],
    };
    assert_eq!(Elite::decode(&e.encode()), Ok(e.clone()));
    assert_eq!((e.max_hp(20), e.regen_per_s()), (40, 1));
    let mut f = Fighter {
        hp: 40,
        max_hp: 40,
        regen_per_s: 1,
    };
    for i in 1..=10 {
        assert_eq!(f.second(5), i == 10);
        f = Fighter::decode(&f.encode()).unwrap();
    }
    assert!(f.second(0));
    assert_eq!(f.hp, 0);
    let e = Elite {
        affixes: vec![Affix::Swift, Affix::Heavy],
    };
    assert_eq!((e.speed_percent(), e.damage_percent()), (130, 150));
    let e = Elite {
        affixes: vec![Affix::Guard, Affix::Fireproof],
    };
    assert_eq!((e.escorts(), e.fire_immune()), (2, true));
}
#[test]
fn affixes_are_distinct_and_judgements_are_stable() {
    assert_eq!(judge(0, &[0]), 7535);
    assert_eq!(judge(0, &[1]), 5700);
    assert_eq!(judge(42, &[1, 2, 3]), 3602);
    for j in 0..10000 {
        let picks = pick_affixes(j, judge(42, &[j.into(), 1]), judge(42, &[j.into(), 2]));
        assert_eq!(picks.len(), if j < 5000 { 1 } else { 2 });
        if picks.len() == 2 {
            assert_ne!(picks[0], picks[1]);
        }
    }
    for first in 0..6 {
        for second in 0..5 {
            let picks = pick_affixes(5000, first, second);
            assert_ne!(picks[0], picks[1]);
        }
    }
}
