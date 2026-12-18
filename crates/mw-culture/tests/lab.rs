mod common;
mod device;
use common::bees;
use device::{ctx, reload, rules, Io};
use mw_culture::*;
use mw_genome::{Gene, GeneBank, KeyedRoller, Roller, Template};

#[test]
fn sample_checks_inventory_and_returns_the_expressed_value() {
    let (s, t, m, _) = bees();
    let mut bank = GeneBank::new();
    let c = ctx(&s, &bank, &t);
    let mut lab = Lab::new(JobKind::Sample, 4, 7, 1);
    let order = Order::Sample {
        genome: m,
        locus: 1,
    };
    lab.submit(order.clone(), &c).unwrap();
    assert_eq!(lab.submit(order, &c), Err(SubmitErr::QueueFull));
    let mut io = Io::new("fluid_extract", 30);
    let r = rules();
    assert_eq!(
        lab.advance_to(0, &r, &c, &mut io).stall,
        Some(StallReason::Supply {
            item: "fluid_extract".into(),
            missing: 90
        })
    );
    assert_eq!(io.stock["fluid_extract"], 30);
    io.stock.insert("fluid_extract".into(), 120);
    lab.advance_to(0, &r, &c, &mut io);
    assert_eq!(io.stock["fluid_extract"], 0);
    lab = reload(&lab);
    assert_eq!(
        lab.advance_to(30000, &r, &c, &mut io).done,
        [(
            30000,
            Done::Sample {
                locus: 1,
                allele: 1
            }
        )]
    );
    assert!(bank.register(&s, 1, 1));
}

#[test]
fn four_registered_injections_are_fifo() {
    let (s, t, mut m, _) = bees();
    m.genes[1] = Gene {
        first: 0,
        second: 1,
    };
    let order = Order::Inject {
        genome: m.clone(),
        locus: 1,
        allele: 2,
    };
    let mut bank = GeneBank::new();
    let mut lab = Lab::new(JobKind::Inject, 1, 2, 4);
    assert_eq!(
        lab.submit(order.clone(), &ctx(&s, &bank, &t)),
        Err(SubmitErr::NotRegistered("keen".into()))
    );
    bank.register(&s, 1, 2);
    let c = ctx(&s, &bank, &t);
    for _ in 0..4 {
        lab.submit(order.clone(), &c).unwrap();
    }
    let mut io = Io::new("carrier", 240);
    m.genes[1] = Gene::pure(2);
    let expected = (1..=4)
        .map(|i| (i * 60000, Done::Genome(m.clone())))
        .collect::<Vec<_>>();
    let got = reload(&lab).advance_to(240000, &rules(), &c, &mut io);
    assert_eq!(got.done, expected);
    assert_eq!(io.stock["carrier"], 0);
}

#[test]
fn mutagen_rejects_invalid_pair_before_debit() {
    let (s, t, m, f) = bees();
    let bank = GeneBank::new();
    let c = ctx(&s, &bank, &t);
    let mut lab = Lab::new(JobKind::Mutagen, 1, 2, 2);
    assert_eq!(
        lab.submit(
            Order::Mutagen {
                mother: m.clone(),
                father: m.clone()
            },
            &c
        ),
        Err(SubmitErr::NoRow(vec![]))
    );
    lab.submit(
        Order::Mutagen {
            mother: m,
            father: f,
        },
        &c,
    )
    .unwrap();
    let mut io = Io::new("mutagen", 120);
    let r = rules();
    let got = lab.advance_to(120000, &r, &c, &mut io);
    assert_eq!(got.power_ms, 64 * 120000);
    assert!(matches!(&got.done[0],(120000,Done::Genome(g)) if g.genes[0]==Gene::pure(2)));
}

#[test]
fn growth_protects_spent_medium_and_delivers_it_once() {
    let (s, t, _, _) = bees();
    let mut bank = GeneBank::new();
    for i in 0..3 {
        bank.register(&s, i, 0);
    }
    let c = ctx(&s, &bank, &t);
    let mut lab = Lab::new(JobKind::Grow, 1, 2, 1);
    lab.submit(
        Order::Grow {
            template: Template {
                kind: "bee".into(),
                picks: vec![0; 3],
            },
            female: true,
        },
        &c,
    )
    .unwrap();
    let mut io = Io::new("culture_medium", 360);
    io.spent_free = 15;
    let r = rules();
    let stalled = lab.advance_to(0, &r, &c, &mut io);
    assert_eq!(
        stalled.stall,
        Some(StallReason::Space {
            item: "fluid_spent_medium".into(),
            missing: 15
        })
    );
    assert_eq!(io.stock["culture_medium"], 360);
    io.spent_free = 30;
    let got = reload(&lab).advance_to(200000, &r, &c, &mut io);
    assert_eq!(got.power_ms, 40_000_000);
    assert!(
        matches!(&got.done[0],(200000,Done::Genome(g)) if g.genes==vec![Gene::pure(0);3] && g.identified==7)
    );
    assert_eq!(got.byproducts, [(200000, "fluid_spent_medium".into(), 30)]);
}

#[test]
fn acclimation_debits_each_step_and_rejects_maximum() {
    let (s, t, mut m, _) = bees();
    let bank = GeneBank::new();
    let c = ctx(&s, &bank, &t);
    let mut lab = Lab::new(JobKind::Acclimate, 1, 2, 1);
    m.genes[2] = Gene::pure(2);
    assert_eq!(
        lab.submit(
            Order::Acclimate {
                genome: m.clone(),
                locus: 2
            },
            &c
        ),
        Err(SubmitErr::AtLimit)
    );
    m.genes[2] = Gene::pure(0);
    lab.submit(
        Order::Acclimate {
            genome: m,
            locus: 2,
        },
        &c,
    )
    .unwrap();
    let mut io = Io::new("acclimation_agent", 480);
    let r = rules();
    for i in 0..4 {
        let got = lab.advance_to(i * 600000, &r, &c, &mut io);
        assert!(got.done.is_empty());
        assert_eq!(io.stock["acclimation_agent"], 360 - 120 * i as u32);
        lab = reload(&lab);
    }
    let got = lab.advance_to(2400000, &r, &c, &mut io);
    assert!(matches!(&got.done[0],(2400000,Done::Genome(g)) if g.genes[2]==Gene::pure(1)));
}

#[test]
fn incubation_needs_two_inputs_and_the_correct_device() {
    let (s, t, m, _) = bees();
    let bank = GeneBank::new();
    let c = ctx(&s, &bank, &t);
    let mut lab = Lab::new(JobKind::Incubate, 1, 2, 1);
    assert_eq!(
        lab.submit(
            Order::Sample {
                genome: m,
                locus: 1
            },
            &c
        ),
        Err(SubmitErr::WrongDevice)
    );
    lab.submit(
        Order::Incubate {
            strain: "yeast".into(),
        },
        &c,
    )
    .unwrap();
    let mut io = Io::new("fruit_puree", 120);
    let r = rules();
    assert!(lab.advance_to(0, &r, &c, &mut io).stall.is_some());
    assert_eq!(io.stock["fruit_puree"], 120);
    io.stock.insert("honey".into(), 30);
    let got = reload(&lab).advance_to(600000, &r, &c, &mut io);
    assert_eq!(got.done, [(600000, Done::Strain("yeast".into()))]);
    assert_eq!(io.stock["fruit_puree"] + io.stock["honey"], 0);
}

#[test]
fn random_orders_and_power_cuts_replay_exactly() {
    let (s, t, m, f) = bees();
    let bank = GeneBank::new();
    let c = ctx(&s, &bank, &t);
    let mut lab = Lab::new(JobKind::Mutagen, 1, 2, 64);
    let r = rules();
    let mut io = Io::new("mutagen", 120 * 64);
    let mut now = 0;
    for event in 0..64 {
        let mut random = KeyedRoller {
            seed: 8,
            subject: 55,
            event,
        };
        let (mother, father) = if random.next(0) < 5000 {
            (m.clone(), f.clone())
        } else {
            (f.clone(), m.clone())
        };
        lab.submit(Order::Mutagen { mother, father }, &c).unwrap();
        io.power = u32::from(random.next(1) % 160);
        let mut split = reload(&lab);
        let mut other = io.clone();
        let end = now + u64::from(random.next(2)) * 40;
        let expected = lab.advance_to(end, &r, &c, &mut io);
        let mut energy = 0;
        let mut done = Vec::new();
        for at in [now, now + (end - now) / 3, end] {
            let report = split.advance_to(at, &r, &c, &mut other);
            done.extend(report.done);
            energy += report.power_ms;
            split = reload(&split);
        }
        assert_eq!(energy, expected.power_ms);
        assert_eq!(done, expected.done);
        assert_eq!(lab, split);
        assert_eq!(io, other);
        now = end;
    }
}
