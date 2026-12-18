use mw_gates::*;

#[test]
fn plot_isolation_and_locker() {
    let real = |item: &str, count| Stack {
        item: item.into(),
        count,
        origin: Origin::Real,
    };
    let steel = real("钢板", 30);
    let gears = Stack {
        item: "齿轮".into(),
        count: 100,
        origin: Origin::Virtual,
    };
    let mut inv = vec![steel.clone()];
    let mut plot = Plot::default();
    assert!(!plot.can_draw("铜板"));
    assert!(!plot.record_produced(&gears));
    plot.record_produced(&real("铜板", 1));
    plot.record_produced(&real("齿轮", 1));
    assert!(plot.can_draw("铜板"));
    assert!(plot.draw("铜板", 10).is_none());
    plot.enter(&mut inv);
    assert!(inv.is_empty());
    assert_eq!(plot.locker(), std::slice::from_ref(&steel));
    assert!(plot.draw("铜板", u32::MAX).is_some());
    assert!(plot.draw("钢板", 1).is_none());
    inv.push(plot.draw("齿轮", 100).unwrap());
    assert_eq!(transfer_out(&inv[0]), Err("虚拟物品不能离开试验地块"));
    assert_eq!(transfer_out(&steel), Ok(()));
    let mut plot = Plot::decode(&plot.encode()).unwrap();
    assert_eq!(plot.leave(&mut inv), [gears]);
    assert!(plot.locker().is_empty());
    assert!(plot.leave(&mut inv).is_empty());
    assert_eq!(inv, [steel]);
    assert!(Plot::contains([-64; 3], [-1; 3]));
    assert!(!Plot::contains([-64; 3], [0; 3]));
}

#[test]
fn permanent_trial_and_offering() {
    let t = Trial::for_zone(1).unwrap();
    assert_eq!(
        t,
        Trial {
            window_ms: 300000,
            need: 60
        }
    );
    for (i, n) in [60, 40, 30, 20, 12, 8].into_iter().enumerate() {
        assert_eq!(Trial::for_zone(i as u8 + 1), Some(Trial { need: n, ..t }));
    }
    let mut s = TrialState::default();
    for (sec, total) in [(50, 20), (250, 40), (400, 40), (420, 60)] {
        assert_eq!(
            s.deliver(&t, sec * 1000, 20),
            TrialProgress {
                in_window: total,
                remaining: 60 - total,
                unlocked: total == 60
            }
        );
        s = TrialState::decode(&s.encode()).unwrap();
    }
    assert_eq!(s.unlocked_at(), Some(420000));
    let mut s = TrialState::default();
    for sec in [50, 100, 150, 500] {
        s.deliver(&t, sec * 1000, 20);
    }
    assert_eq!(s.unlocked_at(), Some(150000));
    assert!(s.deliver(&t, 900000, 99).unlocked);
    assert_eq!(s.refined(), 0);
    s.deliver(&t, 900000, 1);
    assert_eq!(s.refined(), 1);
    assert!(s.try_deliver(&t, 899999, 1).is_err());
    for (n, expected) in [(119, 0), (120, 1), (240, 2)] {
        assert_eq!(offering_yield(n, 60), expected);
    }
    let mut s = TrialState::default();
    s.deliver(&t, 0, 20);
    assert_eq!(s.deliver(&t, 300000, 40).remaining, 20);
    assert!(s.deliver(&t, 300000, 20).unlocked);
}

#[test]
fn random_trial_matches_full_scan() {
    let t = Trial::for_zone(1).unwrap();
    let mut s = TrialState::default();
    let mut log = vec![];
    let mut first = None;
    let mut at = 0;
    let mut seed = 5u64;
    for _ in 0..2000 {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        at += seed % 100001;
        let n = (seed >> 32) as u32 % 20;
        log.push((at, n));
        let total = log
            .iter()
            .filter(|(a, _)| at - a < t.window_ms)
            .map(|(_, n)| n)
            .sum::<u32>();
        if total >= t.need {
            first.get_or_insert(at);
        }
        let p = s.deliver(&t, at, n);
        assert_eq!(p.in_window, total);
        assert_eq!(p.unlocked, first.is_some());
        assert_eq!(s.unlocked_at(), first);
        assert_eq!(TrialState::decode(&s.encode()).unwrap(), s);
    }
}
