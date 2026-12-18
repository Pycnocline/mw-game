use mw_rites::*;

#[test]
fn environment_and_circle() {
    let w = RiteData::builtin().plants;
    let mut plants = [
        Plant {
            weight: w.grass,
            count: 20,
        },
        Plant {
            weight: w.leaves,
            count: 10,
        },
        Plant {
            weight: w.flowers,
            count: 3,
        },
    ];
    let mut a = EnvAltar::new(&plants);
    assert_eq!((a.cap(), a.regen_per_s()), (2700, 27));
    a.step(100_000);
    a.spend(1500).unwrap();
    assert_eq!((a.cur(), a.wait_ms(1500)), (1200, 11_112));
    a.step(11_111);
    assert_eq!(a.wait_ms(1500), 1);
    a.step(1);
    assert_eq!(a.cur(), 1500);
    plants[2].count = 6;
    a.update(&plants);
    assert_eq!((a.cap(), a.regen_per_s()), (3600, 36));
    a.update(&[]);
    assert_eq!((a.cur(), a.wait_ms(1)), (0, u64::MAX));
    assert_eq!([2, 3, 5, 6, 7].map(circle_tier), [0, 1, 2, 2, 3]);
    assert_eq!(
        check_circle(3, 2),
        Err(RiteError::TierTooLow("需要半径 5 以上的法阵".into()))
    );
}
#[test]
fn capacity_and_ordered_feeding() {
    let mut used = 0;
    for (m, n) in [
        (Mod::Base, 2),
        (Mod::Delay, 3),
        (Mod::Boost, 5),
        (Mod::Delay, 6),
    ] {
        used = add_mod(used, m).unwrap();
        assert_eq!(used, n)
    }
    assert_eq!(add_mod(used, Mod::Spread), Err(RiteError::NoCapacity));
    assert_eq!(used, 6);
    let p = FeedPlan {
        steps: vec![(TOUGH, 30), (CAST, 20)],
        craft_ms: 5000,
    };
    let mut s = std::array::from_fn(|_| Source {
        rate_per_s: PIPE_RATE,
        outages: vec![],
    });
    assert_eq!(feed_finish_ms(&p, &s), 10000);
    s[TOUGH].rate_per_s = 5;
    assert_eq!(feed_finish_ms(&p, &s), 13000);
    s[TOUGH].rate_per_s = 10;
    s[CAST].outages = vec![(0, 30000)];
    assert_eq!(feed_finish_ms(&p, &s), 37000);
    s[CAST].outages = vec![(10000, 30000), (0, 20000)];
    assert_eq!(feed_finish_ms(&p, &s), 37000);
    s[CAST].outages = vec![(5000, 6000)];
    assert_eq!(feed_finish_ms(&p, &s), 10000);
    assert!(Source::jar(5).is_none());
    s.fill(Source::jar(4).unwrap());
    assert_eq!(feed_finish_ms(&p, &s), 15000);
    assert_eq!(REINFORCED_JAR_CAP, 256);
}
#[test]
fn altar_and_supply() {
    let a = Altar::new(AltarTier::T2, 4, 4).unwrap();
    assert_eq!((a.speed_per_s(), a.cap_ml()), (40, 18000));
    assert_eq!(a.run_ms(2000, 2000, 0), 50000);
    assert_eq!(a.run_ms(2000, 1200, 10), 110000);
    assert_eq!(a.run_ms(2000, 1200, 0), u64::MAX);
    let b = Altar::new(AltarTier::T2, 0, 8).unwrap();
    assert_eq!(b.run_ms(2000, 2000, 0), 33334);
    assert_eq!(
        Altar::new(AltarTier::T2, 1, 8),
        Err(RiteError::Full("符文槽已满".into()))
    );
    assert_eq!(
        [AltarTier::T1, AltarTier::T2, AltarTier::T3].map(rune_slots),
        [0, 8, 12]
    );
}
#[test]
fn upkeep_and_recovery() {
    let mut a = Account::new(2, 20000).unwrap();
    a.start_zone().unwrap();
    assert!(a.start_zone().is_err());
    assert_eq!(a.balance_ml(), 15000);
    assert!(!a.tick_upkeep(1500000));
    a.deposit(10).unwrap();
    assert!(a.tick_upkeep(999));
    assert!(!a.tick_upkeep(1));
    assert_eq!([1, 2, 3].map(account_cap), [5000, 25000, 125000]);
    assert_eq!(reactor_ml(7), 140);
}
#[test]
fn overcharge_and_refund() {
    let mut t = Tool::new(vec![Module { level: 2, over: 0 }; 3]).unwrap();
    let mut stock = [100; 10];
    for (level, left) in [(3, 100), (4, 84), (5, 52)] {
        t.raise(0, &mut stock).unwrap();
        assert_eq!(
            (t.modules()[0].level, t.load(), stock[RIGID], stock[HEAT]),
            (level, level - 3, left, left)
        );
    }
    let before = stock;
    assert_eq!(
        t.raise(0, &mut stock),
        Err(RiteError::OverLimit("该模块最多超限 2 级".into()))
    );
    assert_eq!(before, stock);
    for i in [1, 1, 2] {
        t.raise(i, &mut stock).unwrap()
    }
    assert_eq!(
        t.raise(2, &mut stock),
        Err(RiteError::Full("负荷已满".into()))
    );
    t.undo_over(0, &mut stock).unwrap();
    assert_eq!(
        (t.modules()[0].level, t.load(), stock[RIGID], stock[HEAT]),
        (4, 2, 52, 52)
    );
}
#[test]
fn reserve_or_wait() {
    let mut spec = [0; 10];
    spec[TOUGH] = 2;
    spec[FLOW] = 1;
    let mut stock = [30; 10];
    let flags = RiteData::builtin().copyable;
    assert_eq!(
        plan_order(&spec, 1, &stock, flags.leather),
        Reply::Ready {
            ms: 6000,
            energy: 120
        }
    );
    assert_eq!(
        plan_order(&spec, 1, &stock, flags.iron_ingot),
        Reply::Refuse("该物品不可复制")
    );
    let wait = reserve_order(&spec, 10, &mut stock, true);
    assert_eq!(
        wait,
        Reply::Wait {
            lacking: (TOUGH, 10)
        }
    );
    assert_eq!(wait.to_string(), "缺韧 10");
    assert_eq!(stock, [30; 10]);
    assert_eq!(
        reserve_order(&spec, 7, &mut stock, true),
        Reply::Ready {
            ms: 42000,
            energy: 840
        }
    );
    assert_eq!((stock[TOUGH], stock[FLOW]), (2, 16));
    assert_eq!(dissolve(&spec), (spec, 40));
    assert!(matches!(
        reserve_order(&[u32::MAX; 10], 1, &mut stock, true),
        Reply::Refuse(_)
    ));
}
#[test]
fn protection_and_inflight_completion() {
    let mut t = Table::default();
    for i in 1..=10 {
        let n = t.on_craft(4, true, 0).unwrap();
        assert_eq!(
            n,
            match i {
                1..=4 => WarpNotice::None,
                5..=9 => WarpNotice::Warn,
                _ => WarpNotice::Stop,
            }
        );
    }
    t.wipe_cloth();
    assert_eq!(t.counter(), 40);
    assert_eq!(t.on_craft(4, true, 0), Err(BatchRefuse::Halted));
    t.finish_started(4, true, 2).unwrap();
    assert_eq!(t.counter(), 42);
    t.stabilize();
    for i in 0..25 {
        assert_eq!(t.on_craft(4, false, 100 - i * 4), Ok(WarpNotice::None));
    }
    assert_eq!(t.on_craft(4, false, 0), Err(BatchRefuse::OutputProtected));
    assert_eq!(t.counter(), 0);
}
#[test]
fn cores_and_recipe_thresholds() {
    let mut z = ZoneCores {
        base_cap: 1000,
        base_regen: 2,
        cores: 0,
    };
    assert_eq!(z.time_to_empty_ms(1000, 10), Some(125000));
    z.place().unwrap();
    assert_eq!(z.time_to_empty_ms(1500, 10), Some(300000));
    assert_eq!(z.time_to_empty_ms(1000, 10), Some(200000));
    z.place().unwrap();
    assert_eq!(z.time_to_empty_ms(2000, 10), Some(1000000));
    assert_eq!(z.time_to_empty_ms(2000, 8), None);
    assert!(z.place().is_err());
    assert_eq!(z.cores, 2);
    assert_eq!(z.remove(1800), 1500);
    let mut spec = [0; 10];
    spec[FLOW] = 200;
    spec[TOUGH] = 80;
    spec[CAST] = 80;
    assert!(node_recipe_ok(69, &spec, true).is_err());
    assert!(node_recipe_ok(70, &spec, false).is_err());
    node_recipe_ok(70, &spec, true).unwrap();
    spec[CAST] -= 1;
    assert_eq!(
        node_recipe_ok(70, &spec, true),
        Err(RiteError::Insufficient(1))
    );
}
