mod common;
use common::*;
use mw_genome::{purpose, roll, Capacity, Dec, Enc, Gene, RollKey};
use mw_husbandry::*;
use std::collections::BTreeMap;

#[test]
fn keyed_birth_uses_shifted_climate_and_inheritance() {
    let r = rules();
    assert_eq!(
        roll(RollKey {
            seed: 891,
            subject: 4,
            event: 0,
            purpose: purpose::mutate(0)
        }),
        1499
    );
    let mut q = queen(0, 1);
    q.mate.genes[0] = Gene::pure(1);
    for humid in [0, 1] {
        let mut io = Io::default();
        io.climate.humid = 0;
        let mut h = Hive::industrial(
            4,
            891,
            Mods {
                humid,
                ..Mods::default()
            },
        )
        .unwrap();
        h.insert_queen(q.clone(), &r).unwrap();
        let mut short = h.clone();
        let got = h.advance_to(240000, &r, &io);
        let HiveEvent::QueenDied { newborn, .. } = &got.events[12] else {
            panic!()
        };
        let g = newborn.princess.as_ref().unwrap();
        let first = if humid == 1 { 2 } else { 0 };
        assert_eq!(g.genes[0], Gene { first, second: 1 });
        if humid == 1 {
            assert_eq!(r.stats(g).species, 1);
        }
        short.advance_to(130000, &r, &io);
        let last = short.advance_to(240000, &r, &io);
        assert_eq!(last.events[6], got.events[12]);
    }
}

fn pod_def() -> (PodDef, [Archive; 1]) {
    let def = PodDef {
        cycle_ms: 30000,
        power_w: 128,
        medium_item: "medium".into(),
        medium_micro: 30,
    };
    let archive = Archive {
        id: "walker".into(),
        drops: [
            ("bone", 1500, true),
            ("thread", 600, true),
            ("crown", 1000, false),
        ]
        .into_iter()
        .map(|(name, rate_milli, simulable)| Drop {
            item: name.into(),
            rate_milli,
            simulable,
        })
        .collect(),
    };
    (def, [archive])
}

#[test]
fn only_simulable_drops_cost_power_and_medium_per_active_cycle() {
    let (def, archives) = pod_def();
    assert_eq!(archives[0].unsimulable(), ["crown"]);
    let mut expected = None;
    for mode in 0..3 {
        let mut p = Pod::new();
        p.set_archive(Some("walker".into()));
        let mut io = Io::default();
        let mut totals = BTreeMap::new();
        let mut energy = 0;
        let times = match mode {
            0 => vec![300000],
            1 => (1..=300).map(|i| i * 1000).collect(),
            _ => vec![145000, 300000],
        };
        for t in times {
            let report = p.advance_to(t, &def, &archives, &mut io);
            assert!(report.stall.is_none());
            energy += report.power_ms;
            for (id, n) in report.produced {
                *totals.entry(id).or_insert(0u32) += n;
            }
            if t == 145000 {
                let mut e = Enc::new();
                p.encode(&mut e);
                let bytes = e.finish();
                p = Pod::decode(&mut Dec::new(&bytes)).unwrap();
                p.encode(&mut e);
                assert_eq!(e.finish(), bytes);
            }
        }
        assert_eq!(energy, 38_400_000);
        assert_eq!(io.medium, 300);
        assert_eq!(totals, [("bone".into(), 15), ("thread".into(), 6)].into());
        assert_eq!(expected.get_or_insert(p.clone()), &p);
    }
}

#[test]
fn blocked_output_keeps_the_paid_medium_and_progress() {
    let (def, archives) = pod_def();
    let mut p = Pod::new();
    let mut io = Io {
        medium: 30,
        cap: Capacity(0),
        ..Io::default()
    };
    p.set_archive(Some("walker".into()));
    for at in [1000, 2000] {
        assert!(matches!(
            p.advance_to(at, &def, &archives, &mut io).stall,
            Some(PodStall::Space(_))
        ));
    }
    io.cap = Capacity(1);
    let first = p.advance_to(12000, &def, &archives, &mut io);
    io.power = 0;
    assert_eq!(p.advance_to(27000, &def, &archives, &mut io).power_ms, 0);
    io.power = 128;
    let last = p.advance_to(47000, &def, &archives, &mut io);
    assert_eq!(first.power_ms + last.power_ms, 30_000 * 128);
    assert_eq!(last.produced, [("bone".into(), 1)]);
    assert_eq!(io.medium, 0);
}

#[test]
fn power_and_climate_changes_preserve_exact_cycle_state() {
    let r = rules();
    let mut h = Hive::industrial(
        4,
        891,
        Mods {
            looped: true,
            ..Mods::default()
        },
    )
    .unwrap();
    h.insert_queen(queen(0, 1), &r).unwrap();
    let mut q = h.clone();
    let mut now = 0;
    for event in 0..100 {
        let random = roll(RollKey {
            seed: 7,
            subject: 9,
            event,
            purpose: 4,
        });
        let mut io = Io {
            power: u32::from(random % 26),
            ..Io::default()
        };
        io.climate.temp = (random % 5) as u8;
        let end = now + u64::from(random) * 20;
        let mut a = HiveReport::default();
        let mut b = HiveReport::default();
        for at in [now, end] {
            let got = h.advance_to(at, &r, &io);
            a.events.extend(got.events);
            a.power_ms += got.power_ms;
        }
        for at in [now, now + (end - now) / 3, end] {
            let got = q.advance_to(at, &r, &io);
            b.events.extend(got.events);
            b.power_ms += got.power_ms;
            let mut e = Enc::new();
            q.encode(&mut e);
            let bytes = e.finish();
            q = Hive::decode(&mut Dec::new(&bytes)).unwrap();
            q.encode(&mut e);
            assert_eq!(e.finish(), bytes);
        }
        assert_eq!(a, b);
        assert_eq!(q, h);
        assert!(q.remainder("base:comb_field") < 100000);
        now = end;
    }
}
