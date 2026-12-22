//! 终局 01 设计篇的验收样例。
use mw_endgame::resolver::*;

const METAL: u32 = 1;
const SAND: u32 = 2;
const TRACE: u32 = 3;

fn kind() -> SampleKind {
    SampleKind {
        item: 100,
        level: 1,
        yields: vec![
            Yield {
                item: METAL,
                full: 600,
            },
            Yield {
                item: SAND,
                full: 300,
            },
            Yield {
                item: TRACE,
                full: 15,
            },
        ],
    }
}

fn rich() -> Intake {
    Intake {
        samples: 9,
        working_ml: 1_000_000,
        out_space_ml: 1_000_000,
    }
}

fn run_batch(r: &mut Resolver) -> Batch {
    r.start(&rich()).unwrap();
    let ms = r.active().unwrap().rings.batch_ms();
    let (left, b) = r.advance(ms, true);
    assert_eq!(left, 0);
    b.unwrap()
}

#[test]
fn yield_table() {
    for (s, metal, sand, trace) in [
        (0u8, 420, 210, [10, 11]),
        (1, 480, 240, [12, 12]),
        (3, 600, 300, [15, 15]),
    ] {
        let mut r = Resolver::new(Rings::new(1, 0, s).unwrap(), 1, kind());
        for t in trace {
            let b = run_batch(&mut r);
            assert_eq!(b.products, vec![(METAL, metal), (SAND, sand), (TRACE, t)]);
        }
    }
}

#[test]
fn time_and_power() {
    for (c, t, s, ms, n, power, energy) in [
        (1, 0, 0, 600_000, 1, 2_000, 1_200_000),
        (1, 2, 1, 200_000, 1, 5_000, 1_000_000),
        (3, 3, 3, 150_000, 3, 10_000, 1_500_000),
    ] {
        let g = Rings::new(c, t, s).unwrap();
        assert_eq!(
            (g.batch_ms(), g.power_per_s(), g.batch_energy()),
            (ms, power, energy)
        );
        assert_eq!(g.compress as u32, n);
    }
    assert!(Rings::new(0, 0, 0).is_none() && Rings::new(1, 4, 0).is_none());
}

#[test]
fn power_cut_pauses_progress() {
    let mut r = Resolver::new(Rings::new(1, 2, 1).unwrap(), 1, kind());
    r.start(&rich()).unwrap();
    assert_eq!(r.advance(80_000, true), (0, None));
    assert_eq!(r.advance(220_000, false), (0, None));
    assert_eq!(r.active().unwrap().progress_ms, 80_000);
    let (left, b) = r.advance(120_000, true);
    assert_eq!(left, 0);
    assert_eq!(b.unwrap().products[2], (TRACE, 12));
    assert!(r.save().remainders.iter().all(|&x| x == 0));
}

#[test]
fn remainder_survives_save() {
    let mut r = Resolver::new(Rings::new(1, 0, 0).unwrap(), 1, kind());
    assert_eq!(run_batch(&mut r).products[2], (TRACE, 10));
    let saved = r.save();
    assert_eq!(saved.remainders, vec![0, 0, 500]);
    let mut r2 = Resolver::new(Rings::new(1, 0, 0).unwrap(), 1, kind());
    assert!(r2.load(&saved));
    assert_eq!(run_batch(&mut r2).products[2], (TRACE, 11));
    assert_eq!(r2.save().remainders, vec![0, 0, 0]);
}

#[test]
fn output_full_blocks_without_drawing() {
    let mut r = Resolver::new(Rings::new(1, 0, 0).unwrap(), 1, kind());
    let tight = Intake {
        out_space_ml: 10_000,
        ..rich()
    };
    assert_eq!(
        r.start(&tight),
        Err(Blocked::OutputSpace { missing_ml: 70_000 })
    );
    assert!(r.active().is_none());
}

#[test]
fn other_blocks() {
    let mut r = Resolver::new(Rings::new(2, 0, 0).unwrap(), 1, kind());
    assert_eq!(
        r.check(&Intake {
            samples: 1,
            ..rich()
        }),
        Err(Blocked::Samples { missing: 1 })
    );
    assert_eq!(
        r.check(&Intake {
            working_ml: 5_000,
            ..rich()
        }),
        Err(Blocked::WorkingFluid { missing_ml: 95_000 })
    );
    let mut hi = kind();
    hi.level = 2;
    let low = Resolver::new(Rings::new(1, 0, 0).unwrap(), 1, hi);
    assert_eq!(
        low.check(&rich()),
        Err(Blocked::LevelTooLow { need: 2, have: 1 })
    );
    r.start(&rich()).unwrap();
    assert_eq!(r.check(&rich()), Err(Blocked::Busy));
}

#[test]
fn rings_locked_at_start_and_multi_sample() {
    let mut r = Resolver::new(Rings::new(3, 3, 3).unwrap(), 1, kind());
    let d = r.start(&rich()).unwrap();
    assert_eq!((d.samples, d.working_ml), (3, 100_000));
    r.set_rings(Rings::new(1, 0, 0).unwrap());
    let (_, b) = r.advance(150_000, true);
    assert_eq!(b.unwrap().products[0], (METAL, 1800));
}
