use mw_rites::*;

fn restored<T: RiteState + std::fmt::Debug + Eq>(x: &T) -> T {
    let bytes = x.to_bytes();
    let copy = T::from_bytes(&bytes).unwrap();
    assert_eq!(&copy, x);
    assert!(T::from_bytes(&bytes[..bytes.len() - 1]).is_err());
    copy
}
#[test]
fn fixed_seed_sequences() {
    let mut seed = 440u32;
    let mut random = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        seed
    };
    let mut tool = Tool::new(vec![Module::default(); 5]).unwrap();
    let mut stock = [10000; 10];
    let mut table = Table::default();
    for _ in 0..1000 {
        let mut a = EnvAltar::new(&[Plant {
            weight: random() % 10,
            count: random() % 12,
        }]);
        let mut b = a.clone();
        let mut total = 0;
        for _ in 0..10 {
            let dt = u64::from(random() % 25000);
            total += dt;
            a.step(dt);
            assert!(a.cur() <= a.cap());
        }
        b.step(total);
        assert_eq!(a, b);
        let mut c = restored(&b);
        c.step(1);
        b.step(1);
        assert_eq!(c, b);
        let spec = std::array::from_fn(|_| random() % 100);
        let mut wallet = [500; 10];
        assert!(matches!(
            reserve_order(&spec, 1, &mut wallet, true),
            Reply::Ready { .. }
        ));
        let (refund, energy) = dissolve(&spec);
        assert_eq!(energy + 120, 160);
        for i in 0..10 {
            assert_eq!(wallet[i] + refund[i], 500 - spec[i]);
            assert_eq!(copy_cost(&spec)[i], 2 * spec[i]);
        }
        let idx = random() as usize % 5;
        let mut twin = restored(&tool);
        let mut other = stock;
        let action = if random() & 4 == 0 {
            Tool::undo_over
        } else {
            Tool::raise
        };
        assert_eq!(
            action(&mut tool, idx, &mut stock),
            action(&mut twin, idx, &mut other)
        );
        assert_eq!((&tool, stock), (&twin, other));
        assert_eq!(
            tool.load(),
            tool.modules().iter().map(|m| m.over).sum::<u8>()
        );
        assert!(tool.load() <= 3);
        if random() % 10 == 0 {
            table.stabilize()
        }
        let mut twin = restored(&table);
        let before = table.counter();
        let free = random() % 20;
        let room = random() % 16;
        let allow = random() & 1 != 0;
        let outcome = table.on_craft(free, allow, room);
        assert_eq!(outcome, twin.on_craft(free, allow, room));
        assert_eq!(table, twin);
        assert_eq!(
            table.counter(),
            before
                + if outcome.is_ok() {
                    free.saturating_sub(room)
                } else {
                    0
                }
        );
    }
}
#[test]
fn validate_and_resume() {
    let mut account = Account::new(3, 7200).unwrap();
    account.start_zone().unwrap();
    account.tick_upkeep(97);
    let mut copy = restored(&account);
    copy.tick_upkeep(321);
    account.tick_upkeep(321);
    assert_eq!(copy, account);
    let a = Altar::new(AltarTier::T3, 2, 8).unwrap();
    assert_eq!(a.run_ms(2000, 1234, 8), restored(&a).run_ms(2000, 1234, 8));
    let mut zone = ZoneCores {
        base_cap: 10,
        base_regen: 1,
        cores: 1,
    };
    let mut copy = restored(&zone);
    copy.place().unwrap();
    zone.place().unwrap();
    assert_eq!(copy, zone);
    zone.cores = 3;
    assert!(ZoneCores::from_bytes(&zone.to_bytes()).is_err());
    assert!(Table::from_bytes(br#"[2,{"lost":0}]"#).is_err());
    let data = include_str!("../data/rites.json");
    for bad in [
        data.replace("\"grass\": 1,", ""),
        data.replace("\"grass\"", "\"extra\": 1,\"grass\""),
        data.replace("2000", "0"),
    ] {
        assert!(RiteData::parse(bad.as_bytes()).is_err());
    }
}
