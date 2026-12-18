mod common;
use common::*;
use mw_genome::{Capacity, Dec, Enc, EnvMiss, Gene, RewriteLog};
use mw_husbandry::*;

fn total(r: &HiveReport) -> u32 {
    r.events
        .iter()
        .map(|e| match e {
            HiveEvent::CycleDone { produced, .. } => produced.iter().map(|p| p.1).sum(),
            _ => 0u32,
        })
        .sum()
}

#[test]
fn twelve_cycles_agree_with_replay_after_save() {
    let r = rules();
    let io = Io {
        power: 0,
        ..Io::default()
    };
    let mut h = Hive::wood(1, 3);
    h.insert_queen(queen(0, 2), &r).unwrap();
    let mut step = h.clone();
    let mut save = h.clone();
    let expected = h.advance_to(240000, &r, &io);
    assert_eq!(total(&expected), 6);
    assert_eq!(h.remainder("base:comb_field"), 24000);
    assert_eq!(expected.power_ms, 0);
    assert_eq!(
        expected
            .events
            .iter()
            .filter(|e| matches!(e, HiveEvent::CycleDone { .. }))
            .count(),
        12
    );
    assert!(
        matches!(&expected.events[12],HiveEvent::QueenDied{at_ms:240000,newborn} if newborn.princess.is_some() && newborn.drones.len()==2)
    );
    let events = (1..=12)
        .flat_map(|i| step.advance_to(i * 20000, &r, &io).events)
        .collect::<Vec<_>>();
    assert_eq!(events, expected.events);
    let mut first = save.advance_to(130000, &r, &io);
    let mut e = Enc::new();
    save.encode(&mut e);
    let mut save = Hive::decode(&mut Dec::new(&e.finish())).unwrap();
    first.events.extend(save.advance_to(240000, &r, &io).events);
    assert_eq!(first, expected);
    assert_eq!(save, h);
    assert_eq!(step, h);
}

#[test]
fn unsuitable_climate_freezes_life() {
    let r = rules();
    let mut h = Hive::wood(0, 0);
    h.insert_queen(queen(0, 2), &r).unwrap();
    let mut io = Io::default();
    io.climate.temp = 0;
    assert_eq!(
        h.advance_to(0, &r, &io).events,
        [HiveEvent::Stalled {
            at_ms: 0,
            why: Stall::Env(vec![EnvMiss::TempLow(1)])
        }]
    );
    assert_eq!(h.life_left(), 12);
    io.climate.temp = 1;
    assert!(h.advance_to(100000, &r, &io).events.is_empty());
    assert!(matches!(
        h.advance_to(340000, &r, &io).events[12],
        HiveEvent::QueenDied { at_ms: 340000, .. }
    ));
}
#[test]
fn industrial_energy_excludes_interrupted_time() {
    let r = rules();
    let mut h = Hive::industrial(
        0,
        0,
        Mods {
            yield_n: 2,
            ..Mods::default()
        },
    )
    .unwrap();
    h.insert_queen(queen(0, 1), &r).unwrap();
    let mut paused = h.clone();
    let mut io = Io::default();
    let got = h.advance_to(200000, &r, &io);
    assert_eq!(
        (total(&got), h.remainder("base:comb_field"), got.power_ms),
        (7, 20000, 4800000)
    );
    assert_eq!(paused.advance_to(50000, &r, &io).power_ms, 1200000);
    io.power = 20;
    assert_eq!(
        paused.advance_to(50000, &r, &io).events,
        [HiveEvent::Stalled {
            at_ms: 50000,
            why: Stall::Power { have: 20, need: 24 }
        }]
    );
    assert_eq!(paused.advance_to(90000, &r, &io), HiveReport::default());
    assert_eq!(paused.progress_ms(), 10000);
    io.power = 24;
    paused.advance_to(90000, &r, &io);
    let resumed = paused.advance_to(100000, &r, &io);
    assert_eq!(resumed.power_ms, 240000);
    assert!(matches!(
        resumed.events[0],
        HiveEvent::CycleDone { at_ms: 100000, .. }
    ));
}

#[test]
fn cap_and_comparison_use_the_most_efficient_combination() {
    let r = rules();
    for (yield_n, expected, loss) in [(3, 10, 100000), (2, 9, 0)] {
        let mut h = Hive::industrial(
            0,
            0,
            Mods {
                yield_n,
                ..Mods::default()
            },
        )
        .unwrap();
        h.insert_queen(queen(3, 1), &r).unwrap();
        let got = h.advance_to(200000, &r, &Io::default());
        assert_eq!(total(&got), expected);
        assert_eq!(h.remainder("base:comb_ore_iron"), 0);
        let discarded = got
            .events
            .iter()
            .map(|e| match e {
                HiveEvent::CycleDone { discarded, .. } => discarded.iter().map(|p| p.1).sum(),
                _ => 0u64,
            })
            .sum::<u64>();
        assert_eq!(discarded, loss);
    }
    assert_eq!(
        min_energy_per_share(500, 1, &[70, 100, 130, 170], 20000),
        753
    );
    assert_eq!(r.check_budget(&[("iron".into(), 700)].into()), Ok(()));
    assert!(r.check_budget(&[("iron".into(), 800)].into()).unwrap_err()[0].contains("ore_iron"));
}

#[test]
fn reserve_last_output_and_offspring_before_work() {
    let r = rules();
    let mut h = Hive::wood(4, 5);
    let mut io = Io::default();
    // 2 cycles, then 7 with the new queen, leave 60,000.
    h.insert_queen(queen(0, 1), &r).unwrap();
    h.advance_to(40000, &r, &io);
    h.take_queen();
    let mut q = queen(0, 1);
    q.genome.genes[2] = Gene::pure(0);
    h.insert_queen(q, &r).unwrap();
    h.advance_to(160000, &r, &io);
    io.cap = Capacity(1);
    let events = h.advance_to(180000, &r, &io).events;
    assert_eq!(h.life_left(), 1);
    assert_eq!(h.remainder("base:comb_field"), 60_000);
    assert_eq!(
        events.last(),
        Some(&HiveEvent::Stalled {
            at_ms: 180000,
            why: Stall::Space(vec![("*".into(), 3)])
        })
    );
    io.cap = Capacity(4);
    h.advance_to(180000, &r, &io);
    assert!(matches!(
        h.advance_to(200000, &r, &io).events[1],
        HiveEvent::QueenDied { .. }
    ));
}

#[test]
fn module_limits_and_loop_reserve_only_spare_drones() {
    let m = Mods {
        yield_n: 3,
        life: true,
        looped: true,
        ..Mods::default()
    };
    assert!(m.validate().is_err());
    assert!(Mods {
        temp: 1,
        humid: 2,
        ..Mods::default()
    }
    .validate()
    .is_err());
    let m = Mods {
        yield_n: 3,
        temp: 1,
        ..Mods::default()
    };
    assert_eq!(m.validate(), Ok(()));
    assert_eq!(m.power_w(), 38);
    let mut h = Hive::industrial(
        1,
        2,
        Mods {
            looped: true,
            ..Mods::default()
        },
    )
    .unwrap();
    let r = rules();
    h.insert_queen(queen(0, 1), &r).unwrap();
    let io = Io {
        cap: Capacity(1),
        ..Io::default()
    };
    let events = h.advance_to(240000, &r, &io).events;
    assert!(
        matches!(&events[12],HiveEvent::QueenDied{newborn,..} if newborn.princess.is_none() && newborn.drones.len()==1)
    );
    assert_eq!(h.life_left(), 12);
    assert_eq!(h.advance_to(241000, &r, &io).power_ms, 10000);
}

#[test]
fn only_base_species_can_be_fallbacks() {
    let r = rules();
    let fb = r.fallbacks();
    assert_eq!(fb.0["dew"], "shade");
    let mut source: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/bees.json")).unwrap();
    for id in ["absent", "dew"] {
        source["species"][4]["fallback"] = id.into();
        assert!(BeeRules::from_json(&source.to_string()).is_err());
    }
    let mut h = Hive::wood(1, 2);
    h.insert_queen(queen(4, 1), &r).unwrap();
    let mut e = Enc::new();
    h.encode(&mut e);
    source["species"].as_array_mut().unwrap().pop();
    source["schema"]["loci"][0]["alleles"]
        .as_array_mut()
        .unwrap()
        .pop();
    let base = BeeRules::from_json(&source.to_string()).unwrap();
    let mut log = RewriteLog::default();
    let mut loaded = Hive::decode_for(&mut Dec::new(&e.finish()), &base, &fb, &mut log).unwrap();
    assert_eq!(log.rows[&("dew".into(), "shade".into())], 4);
    assert_eq!(loaded.take_queen().unwrap(), queen(1, 1));
}
