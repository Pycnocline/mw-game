mod common;
use common::*;
use mw_crops::*;
use mw_genome::{Capacity, Dec, Enc, EnvMiss};

fn wheat(water_micro: u32) -> (Greenhouse, GhStock) {
    let mut gh = Greenhouse::new(3);
    gh.set_slot(0, 0, SEED, 64, 0).unwrap();
    (
        gh,
        GhStock {
            fertilizer: 6,
            water_micro,
            ..Default::default()
        },
    )
}

#[test]
fn one_group_pays_exact_water_and_whole_fertilizers() {
    let (mut g, mut stock) = wheat(5000);
    let events = g.advance_to(
        171432,
        TEMPERATE,
        &mut stock,
        &table(),
        100,
        &Capacity(1000),
    );
    assert_eq!(
        events,
        [
            GhEvent::Harvest {
                slot: 0,
                at_ms: 171432,
                items: 172
            },
            GhEvent::Blocked {
                slot: 0,
                at_ms: 171432,
                why: GhBlock::Nutrient {
                    need: 128,
                    have: 88
                }
            }
        ]
    );
    assert_eq!(g.pool(), 88);
    assert_eq!(
        stock,
        GhStock {
            fertilizer: 0,
            water_micro: 2440,
            ..Default::default()
        }
    );
    assert_eq!(g.remainder(0), Some(80_000));
}

#[test]
fn insufficient_water_stalls_and_restarts_at_observation() {
    let (mut g, mut stock) = wheat(1880);
    let t = table();
    let events = g.advance_to(90000, TEMPERATE, &mut stock, &t, 100, &Capacity(1000));
    assert_eq!(
        events,
        [GhEvent::Blocked {
            slot: 0,
            at_ms: 85716,
            why: GhBlock::Water { missing: 40 }
        }]
    );
    assert_eq!(
        (stock.fertilizer, stock.water_micro, g.pool()),
        (3, 600, 44)
    );
    stock.water_micro += 2000;
    assert!(g
        .advance_to(100000, TEMPERATE, &mut stock, &t, 100, &Capacity(1000))
        .is_empty());
    assert_eq!(
        g.advance_to(185716, TEMPERATE, &mut stock, &t, 100, &Capacity(1000))[0],
        GhEvent::Harvest {
            slot: 0,
            at_ms: 185716,
            items: 172
        }
    );
}

#[test]
fn shifts_and_slot_limits_do_not_block_other_groups() {
    let (mut g, mut stock) = wheat(5000);
    assert_eq!(g.power_w(), 34);
    assert!(g.set_shift(2, 0).is_err());
    g.set_shift(1, 0).unwrap();
    assert_eq!(g.power_w(), 42);
    g.set_slot(1, 3, SEED, 1, 0).unwrap();
    let events = g.advance_to(
        171432,
        TEMPERATE.shifted(-2, 0),
        &mut stock,
        &table(),
        100,
        &Capacity(1000),
    );
    assert_eq!(
        events[0],
        GhEvent::Blocked {
            slot: 1,
            at_ms: 0,
            why: GhBlock::Climate(vec![EnvMiss::TempLow(1)])
        }
    );
    assert_eq!(
        events[1],
        GhEvent::Harvest {
            slot: 0,
            at_ms: 171432,
            items: 172
        }
    );
    g.set_shift(0, 0).unwrap();
    for i in 2..8 {
        g.set_slot(i, 0, SEED, 1, 171432).unwrap();
    }
    assert_eq!(g.power_w(), 48);
    assert!(g.set_slot(8, 0, SEED, 1, 171432).is_err());
    let mut h = Greenhouse::new(4);
    h.set_shift(-2, 2).unwrap();
    assert!(h.set_shift(i8::MIN, 0).is_err());
    h.set_slot(31, 0, SEED, 64, 0).unwrap();
    assert!(h.set_slot(0, 0, SEED, 65, 0).is_err());
    assert!(h.set_slot(0, 0, SEED, 0, 0).is_err());
}

#[test]
fn full_output_preserves_whole_batch_across_reload() {
    let (mut g, mut stock) = wheat(5000);
    let t = table();
    assert_eq!(
        g.advance_to(200000, TEMPERATE, &mut stock, &t, 100, &Capacity(171)),
        [GhEvent::Blocked {
            slot: 0,
            at_ms: 171432,
            why: GhBlock::Output(vec![("*".into(), 1)])
        }]
    );
    assert_eq!(g.remainder(0), Some(0));
    assert!(g.set_slot(0, 1, SEED, 1, 200000).is_err());
    let mut e = Enc::new();
    g.encode(&mut e);
    let bytes = e.finish();
    for i in 0..bytes.len() {
        assert!(Greenhouse::decode(&mut Dec::new(&bytes[..i])).is_err());
    }
    let mut g = Greenhouse::decode(&mut Dec::new(&bytes)).unwrap();
    assert!(g
        .advance_to(210000, TEMPERATE, &mut stock, &t, 100, &Capacity(171))
        .is_empty());
    assert_eq!(
        g.advance_to(220000, TEMPERATE, &mut stock, &t, 100, &Capacity(172))[0],
        GhEvent::Harvest {
            slot: 0,
            at_ms: 220000,
            items: 172
        }
    );
    assert_eq!(g.remainder(0), Some(80_000));
}

#[test]
fn greenhouse_substrate_is_per_slot_and_cap_is_per_plant() {
    let t = table();
    let mut g = Greenhouse::new(3);
    let mut stock = GhStock {
        fertilizer: 6,
        water_micro: 5000,
        ..Default::default()
    };
    g.set_slot(0, t.index("ore_iron").unwrap(), SEED, 64, 0)
        .unwrap();
    assert_eq!(
        g.advance_to(0, TEMPERATE, &mut stock, &t, 100, &Capacity(1000)),
        [GhEvent::Blocked {
            slot: 0,
            at_ms: 0,
            why: GhBlock::Substrate("base:ore_iron".into())
        }]
    );
    g.set_substrate(0, Some("base:ore_iron")).unwrap();
    g.advance_to(500, TEMPERATE, &mut stock, &t, 100, &Capacity(1000));
    g.set_substrate(0, None).unwrap();
    assert_eq!(
        g.advance_to(171932, TEMPERATE, &mut stock, &t, 100, &Capacity(1000))[0],
        GhEvent::Harvest {
            slot: 0,
            at_ms: 171932,
            items: 64
        }
    );
    assert_eq!(g.remainder(0), Some(0));
}

/// 手算：性状全 0 的小麦一个阶段 60 秒，暖着只要 48 秒。温水 600 毫升够前两个阶段（各 250），
/// 剩 100 不够第三个，后两个阶段照常：48 + 48 + 60 + 60 = 216 秒收获，收获后又该开新一轮。
#[test]
fn warm_water_shortens_the_stages_it_can_pay_for() {
    const PLAIN: Traits = Traits {
        growth: 0,
        fruit: 0,
        resist: 0,
    };
    let harvest_at = |warm_ml| {
        let mut g = Greenhouse::new(3);
        g.set_slot(0, 0, PLAIN, 1, 0).unwrap();
        let mut stock = GhStock {
            fertilizer: 9,
            water_micro: 1000,
            warm_ml,
        };
        let events = g.advance_to(
            250_000,
            TEMPERATE,
            &mut stock,
            &table(),
            100,
            &Capacity(1000),
        );
        let at = events.iter().find_map(|e| match e {
            GhEvent::Harvest { at_ms, .. } => Some(*at_ms),
            _ => None,
        });
        (at, stock.warm_ml)
    };
    assert_eq!(harvest_at(0), (Some(240_000), 0));
    assert_eq!(harvest_at(600), (Some(216_000), 100));
}
