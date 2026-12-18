//! Acceptance samples of docs/design/magic/essence-research.md and
//! essence-power-bridge.md, run from second 0.
use mw_magic::*;
use mw_power::{Port, PowerClient};
use std::collections::BTreeMap;

fn sp(p: &[(Essence, u32)]) -> Spectrum {
    Spectrum::new(p)
}
use Essence::*;

fn recipe(id: u32, out: &str, n: u32, ins: &[(&str, u32)], tag: Essence) -> DeriveRecipe {
    DeriveRecipe {
        id,
        output: out.into(),
        out_count: n,
        inputs: ins.iter().map(|(k, q)| (k.to_string(), *q)).collect(),
        tag,
        production: true,
    }
}

fn base() -> BTreeMap<String, Spectrum> {
    [("iron", sp(&[(Rigid, 4)])), ("coal", sp(&[(Heat, 4)]))]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect()
}

#[test]
fn steel_spectrum() {
    let r = recipe(1, "steel", 1, &[("iron", 1), ("coal", 2)], Heat);
    let got = derive_spectra(&base(), &[r], &BTreeMap::new()).unwrap();
    assert_eq!(got["steel"], sp(&[(Rigid, 2), (Heat, 5)]));
    let r2 = recipe(1, "steel", 2, &[("iron", 1), ("coal", 2)], Heat);
    let got = derive_spectra(&base(), &[r2], &BTreeMap::new()).unwrap();
    assert_eq!(got["steel"], sp(&[(Rigid, 1), (Heat, 3)]));
}

#[test]
fn chosen_source_and_order_independence() {
    let a = recipe(1, "steel", 1, &[("iron", 1), ("coal", 2)], Heat);
    let b = recipe(2, "steel", 1, &[("iron", 1)], Rigid);
    let mut rec = DeriveRecipe {
        production: false,
        ..recipe(3, "iron", 1, &[("steel", 1)], Decay)
    };
    rec.output = "iron_scrap".into();
    let pick: BTreeMap<_, _> = [("steel".to_string(), 1)].into();
    let fwd = derive_spectra(&base(), &[a.clone(), b.clone(), rec.clone()], &pick).unwrap();
    let rev = derive_spectra(&base(), &[rec, b.clone(), a.clone()], &pick).unwrap();
    assert_eq!(fwd, rev);
    assert_eq!(fwd["steel"], sp(&[(Rigid, 2), (Heat, 5)]));
    let none = derive_spectra(&base(), &[a, b], &BTreeMap::new());
    assert_eq!(
        none,
        Err(DeriveError::Ambiguous {
            item: "steel".into(),
            recipes: vec![1, 2]
        })
    );
}

#[test]
fn cycle_reported_the_same_either_order() {
    let a = recipe(1, "a", 1, &[("b", 1)], Heat);
    let b = recipe(2, "b", 1, &[("a", 1)], Heat);
    let x = derive_spectra(&base(), &[a.clone(), b.clone()], &BTreeMap::new());
    let y = derive_spectra(&base(), &[b, a], &BTreeMap::new());
    assert_eq!(x, y);
    assert_eq!(x, Err(DeriveError::Cycle(vec!["a".into(), "b".into()])));
}

#[test]
fn missing_source() {
    let r = recipe(1, "x", 1, &[("ghost", 1)], Heat);
    let e = derive_spectra(&base(), &[r], &BTreeMap::new());
    assert_eq!(
        e,
        Err(DeriveError::MissingSource {
            item: "ghost".into(),
            needed_by: 1
        })
    );
}

fn run(f: &mut Furnace, from: u64, to: u64) {
    let mut t = from;
    loop {
        let reqs = f.requests(t);
        let grant: Vec<u64> = reqs.iter().map(|r| r.demand).collect();
        f.step(t, &grant);
        match f.next_event_ms(t) {
            Some(n) if n <= to => t = n,
            _ => break,
        }
    }
    f.step(
        to,
        &f.requests(to).iter().map(|r| r.demand).collect::<Vec<_>>(),
    );
}

#[test]
fn furnace_output_protection() {
    let port = Port {
        node: 0,
        tier: 0,
        width: 1,
        seq: 0,
    };
    let mut f = Furnace::new(port);
    f.order(sp(&[(Rigid, 2), (Heat, 5)]), 20);
    run(&mut f, 0, 48_000);
    assert_eq!(
        (f.finished(), f.tanks()[Rigid], f.tanks()[Heat]),
        (12, 24, 60)
    );
    assert_eq!(
        f.waiting(),
        Some(Waiting {
            essence: Heat,
            short: 1
        })
    );
    run(&mut f, 48_000, 50_000);
    assert_eq!(f.take(50_000, Heat, 30), 30);
    run(&mut f, 50_000, 74_000);
    assert_eq!(
        (f.finished(), f.tanks()[Rigid], f.tanks()[Heat]),
        (18, 36, 60)
    );
    assert!(f.waiting().is_some());
    run(&mut f, 74_000, 80_000);
    f.take(80_000, Heat, 10);
    run(&mut f, 80_000, 88_000);
    assert_eq!(
        (f.finished(), f.tanks()[Rigid], f.tanks()[Heat]),
        (20, 40, 60)
    );
    assert_eq!(f.spent_milli(), 800_000);
}

#[test]
fn field_tower() {
    let go = |step: u64| {
        let mut z = Zone::new(1000, 2);
        let mut t = [Tower::new(10, u64::MAX)];
        let mut now = 0;
        let mut at125 = (0, 0);
        while now < 200_000 {
            z.step(step, &mut t);
            now += step;
            if now == 125_000 {
                at125 = (z.cur, t[0].tank);
            }
        }
        (at125, t[0].tank, z.cur)
    };
    let fine = go(100);
    assert_eq!(fine, ((0, 1250), 1400, 0));
    assert_eq!(go(1000).1, 1400);
    assert_eq!(go(200_000).1, 1400);
}

#[test]
fn stability_samples() {
    let a = Some("x");
    let full = [a, a, a, a, a, a, a, a];
    assert_eq!(stability(&full, 60).value, 80);
    let s = stability(&[a, a, a, a, a, a, None, a], 60);
    assert_eq!((s.value, s.unpaired), (55, vec![3]));
    // 4 pedestals as two pairs: 60. Remove one: 35.
    let pairs = [a, a, None, None, a, a, None, None];
    assert_eq!(stability(&pairs, 60).value, 60);
    assert!(stability(&pairs, 60).ok());
    let lone = [a, a, None, None, a, None, None, None];
    let s = stability(&lone, 60);
    assert_eq!(
        (s.value, s.deficit(), s.unpaired.clone()),
        (35, 25, vec![2])
    );
}

#[test]
fn burner_cut_invariant() {
    let run = |step: u64| {
        let mut b = Burner::with_heat(9);
        let (mut got, mut t) = (0, 0);
        while t < 6_000 {
            got += b.draw(8, step);
            t += step;
        }
        (got, b.heat)
    };
    assert_eq!(run(100), (36_000, 0));
    assert_eq!(run(6_000), (36_000, 0));
    assert_eq!(run(7), (36_000, 0));
}

#[test]
fn arbitrage_guard() {
    let steel = sp(&[(Rigid, 2), (Heat, 5)]);
    let m: BTreeMap<_, _> = [("steel".to_string(), steel)].into();
    assert!(check_no_arbitrage(&m, 4).is_ok()); // spends 40, gains 20
    let hot = sp(&[(Heat, 11)]);
    let m: BTreeMap<_, _> = [("hot".to_string(), hot)].into();
    assert!(check_no_arbitrage(&m, 4).is_ok()); // 55 > 44
    let bad = check_no_arbitrage(&m, 6).unwrap_err();
    assert_eq!((bad[0].spent, bad[0].gained), (55_000, 66_000));
    let c12 = sp(&[(Heat, 12)]);
    assert_eq!(dissolve_ms(&c12), 6000);
    assert_eq!(
        cauldron(&Spectrum::default(), &steel),
        Ok(sp(&[(Rigid, 1), (Heat, 2)]))
    );
}
