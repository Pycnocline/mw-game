mod common;
use common::{bees, Site};
use mw_culture::*;
use mw_genome::{inherit, mutate_child, EnvMiss, Gene, Genome, KeyedRoller};
use std::collections::BTreeSet;

fn target(locus: usize, want: Want) -> Target {
    Target { locus, want }
}
fn reach(n: u128, d: u128, basis_points: u16, tries: u64) -> Preview {
    Preview::Reach {
        ratio: Ratio { num: n, den: d },
        basis_points,
        below_one_bp: basis_points == 0,
        tries,
    }
}

#[test]
fn expressions_and_contains_differ_for_hidden_variants() {
    let (s, t, mut a, b) = bees();
    let work = target(1, Want::Expressed(2));
    let tol = target(2, Want::Expressed(1));
    assert_eq!(preview(&s, &a, &b, &[work], None), reach(1, 4, 2500, 4));
    assert_eq!(
        preview(&s, &a, &b, &[work, tol], None),
        reach(1, 8, 1250, 8)
    );
    assert_eq!(
        preview(&s, &a, &b, &[work, work], None),
        reach(1, 4, 2500, 4)
    );
    let m = Some(MutInput {
        table: &t,
        site: &Site,
    });
    let nectar = target(0, Want::Contains(2));
    assert_eq!(preview(&s, &a, &b, &[nectar], m), reach(3, 20, 1500, 7));
    assert_eq!(
        preview(&s, &a, &b, &[target(0, Want::Expressed(2))], m),
        Preview::Unreachable {
            needs_more_generations: true
        }
    );
    assert_eq!(
        preview(&s, &a, &b, &[nectar], None),
        Preview::Unreachable {
            needs_more_generations: false
        }
    );
    a.identified = 0;
    assert_eq!(
        preview(&s, &a, &b, &[tol, work, tol], None),
        Preview::Locked(vec![1, 2])
    );
}

#[test]
fn ordered_mutation_branches_agree_with_one_hundred_thousand_draws() {
    let (s, mut t, a, b) = bees();
    let mut second = t.rules[0].clone();
    second.chance = 2000;
    t.rules.push(second);
    let input = Some(MutInput {
        table: &t,
        site: &Site,
    });
    let got = preview(&s, &a, &b, &[target(0, Want::Contains(2))], input);
    // 0.15 + 0.85 * 0.2
    assert_eq!(got, reach(8, 25, 3200, 4));
    let mut hits = 0u32;
    for event in 0..100000 {
        let mut r = KeyedRoller {
            seed: 42,
            subject: 4,
            event,
        };
        let mut child = inherit(&s, &a, &b, &mut r);
        mutate_child(&s, &t, &a, &b, &Site, &mut r, &mut child);
        hits += u32::from(child.genes[0].first == 2);
    }
    assert!(hits.abs_diff(32000) < 2000);
}

#[test]
fn sub_basis_point_nonzero_is_still_reachable() {
    let (mut s, _, _, _) = bees();
    s.loci = (0..7)
        .map(|i| {
            let mut l = s.loci[1].clone();
            l.id = i.to_string();
            l
        })
        .collect();
    let g = Genome {
        genes: vec![
            Gene {
                first: 1,
                second: 2
            };
            7
        ],
        identified: 127,
    };
    let wants: Vec<_> = (0..7).map(|i| target(i, Want::Expressed(2))).collect();
    assert_eq!(preview(&s, &g, &g, &wants, None), reach(1, 16384, 0, 16384));
}

#[test]
fn atlas_hides_pair_or_result_until_discovered() {
    let (s, t, a, mut b) = bees();
    assert_eq!(
        atlas_rows(&t, &s, &a, &b, &BTreeSet::new()),
        [AtlasRow {
            row: 0,
            result: None,
            chance: 1500
        }]
    );
    assert_eq!(atlas_rows(&t, &s, &a, &b, &[2].into())[0].result, Some(2));
    b.identified = 6;
    assert!(atlas_rows(&t, &s, &a, &b, &[2].into()).is_empty());
}

#[test]
fn normalized_ratios_are_commutative_and_avoid_intermediate_overflow() {
    for i in 1..1000 {
        let a = Ratio::new(i * 15, 21000);
        let b = Ratio::new(13 * i + 1, 45000);
        assert_eq!(a.add(b), b.add(a));
        assert_eq!(a.mul(b), b.mul(a));
        assert_eq!(a, Ratio::new(i, 1400));
        assert_eq!(a.basis_points(), (i * 10000 / 1400) as u16);
    }
    assert_eq!(Ratio::new(0, 5).tries(), None);
    assert_eq!(Ratio::new(1, u128::MAX).tries(), Some(u64::MAX));
    assert_eq!(Ratio::new(u128::MAX - 1, u128::MAX).basis_points(), 9999);
    assert_eq!(
        Ratio::new(1, u128::MAX).mul(Ratio::new(u128::MAX, 1)),
        Ratio::new(1, 1)
    );
}

#[test]
fn stable_stall_order_controls_eta() {
    use StallReason::*;
    let a = Power { have: 2, need: 4 };
    let b = Env(vec![EnvMiss::TempLow(1)]);
    let c = Space {
        item: "comb".into(),
        missing: 1,
    };
    let reasons = StallReport::new(vec![c.clone(), b.clone(), a.clone(), Overvolt]);
    assert_eq!(reasons.primary(), Some(&a));
    assert_eq!(reasons.all(), [a, Overvolt, b.clone(), c.clone()]);
    assert!(reasons.eta_empty());
    assert_eq!(StallReport::new(vec![c, b.clone()]).primary(), Some(&b));
    assert!(!StallReport::new(vec![Capped {
        item: "dust".into(),
        discarded: 12
    }])
    .eta_empty());
}
