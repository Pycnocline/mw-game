use mw_genome::*;

fn schema() -> Schema {
    Schema::from_json(include_str!("fixtures/bee_schema.json")).unwrap()
}

fn gene(first: u16, second: u16) -> Gene {
    Gene { first, second }
}

fn bee(work: Gene) -> Genome {
    Genome {
        genes: vec![Gene::pure(0), work, Gene::pure(0)],
        identified: 7,
    }
}

#[test]
fn replay_keys_and_purpose_ranges() {
    let vectors = [
        (0, 0, 0, 0, 6776),
        (1, 2, 3, 4, 4587),
        (42, 7, 0, 0x0100_0000, 9621),
        (42, 7, 1, 0x0100_0000, 4384),
        (0xdeadbeef, 1000, 5, 0x0200_0003, 1809),
    ];
    for (seed, subject, event, purpose, expected) in vectors {
        let key = RollKey {
            seed,
            subject,
            event,
            purpose,
        };
        let mut r = KeyedRoller {
            seed,
            subject,
            event,
        };
        assert_eq!(roll(key), expected);
        assert_eq!(r.next(purpose), expected);
        r.next(purpose::CROPS);
        assert_eq!(r.next(purpose), expected);
    }
    assert_eq!(purpose::inherit(31, 1), 0x0100_1f01);
    assert_eq!(purpose::mutate(65535), 0x0200_ffff);
    assert_eq!(
        [purpose::CROPS, purpose::HUSB, purpose::CULTURE],
        [0x1000_0000, 0x2000_0000, 0x3000_0000]
    );
}

#[test]
fn deterministic_histogram_and_preview() {
    let s = schema();
    let both = bee(gene(2, 1));
    let paths = offspring_dist(both.genes[1], both.genes[1]);
    assert_eq!(
        paths,
        [
            (gene(2, 2), 1),
            (gene(2, 1), 1),
            (gene(1, 2), 1),
            (gene(1, 1), 1)
        ]
    );
    let mut bins = [0u32; 10];
    let mut seen = [0u32; 4];
    for event in 0..100_000 {
        let mut r = KeyedRoller {
            seed: 42,
            subject: 7,
            event,
        };
        let value = r.next(purpose::inherit(0, 0));
        assert!(value < ROLL_RANGE);
        bins[(value / 1000) as usize] += 1;
        let child = inherit(&s, &both, &both, &mut r);
        let ix = paths
            .iter()
            .position(|(g, _)| g == &child.genes[1])
            .unwrap();
        seen[ix] += 1;
    }
    assert!(bins.iter().all(|n| n.abs_diff(10_000) < 500), "{bins:?}");
    assert!(seen.iter().all(|n| n.abs_diff(25_000) < 500), "{seen:?}");
}

#[test]
fn expression_precedence_and_order_of_parent_rolls() {
    let s = schema();
    let mother = bee(gene(2, 1));
    let father = bee(gene(2, 2));
    for (work, expected) in [
        (gene(2, 1), 1),
        (gene(1, 2), 1),
        (gene(2, 2), 2),
        (gene(0, 2), 0),
    ] {
        assert_eq!(bee(work).expressed(&s, 1), expected);
    }
    let mut pair = mother.clone();
    pair.genes[0] = gene(0, 1);
    assert_eq!(pair.expressed(&s, 0), 0);
    for (roll, expected) in [(3000, 2), (4999, 2), (5000, 1), (7000, 1)] {
        let mut r = SeqRoller::new(&[0, 0, roll, 0, 0, 0]);
        let child = inherit(&s, &mother, &father, &mut r);
        assert_eq!(child.genes[1], gene(expected, 2));
        assert_eq!(child.expressed(&s, 1), expected);
        assert_eq!(child.identified, 0);
        assert_eq!(r.left(), 0);
    }
    let mut r = SeqRoller::new(&[5000; 6]);
    assert_eq!(inherit(&s, &father, &father, &mut r).genes, father.genes);
}

#[test]
fn randomized_children_follow_parent_side_and_round_trip() {
    let s = schema();
    for event in 0..1024 {
        let mut r = KeyedRoller {
            seed: 7,
            subject: 101,
            event,
        };
        let mut parent = |tag: u32| Genome {
            genes: (0u32..3)
                .map(|i| gene(r.next(tag + i * 2) % 3, r.next(tag + i * 2 + 1) % 3))
                .collect(),
            identified: 7,
        };
        let (mother, father) = (parent(100), parent(200));
        let seq = (0..6).map(|i| r.next(i)).collect::<Vec<_>>();
        let child = inherit(&s, &mother, &father, &mut SeqRoller::new(&seq));
        assert_eq!(child.validate(&s), Ok(()));
        for (i, g) in child.genes.iter().enumerate() {
            let m = mother.genes[i];
            let f = father.genes[i];
            assert_eq!(g.first, if seq[i * 2] < 5000 { m.first } else { m.second });
            assert_eq!(
                g.second,
                if seq[i * 2 + 1] < 5000 {
                    f.first
                } else {
                    f.second
                }
            );
        }
        let mut e = Enc::new();
        write_genome(&mut e, &s, &child);
        let bytes = e.finish();
        let back = read_genome(
            &mut Dec::new(&bytes),
            &s,
            &Fallbacks::default(),
            &mut RewriteLog::default(),
        )
        .unwrap();
        assert_eq!(back, child);
        write_genome(&mut e, &s, &back);
        assert_eq!(e.finish(), bytes);
    }
}

#[test]
#[should_panic(expected = "test roll sequence exhausted")]
fn test_source_never_recycles() {
    SeqRoller::new(&[]).next(1);
}

#[test]
fn ordered_upgrades_and_injection_are_atomic() {
    let s = schema();
    let mut g = bee(gene(0, 1));
    g.identified = 0;
    assert_eq!(sample_allele(&s, &g, 1), 1);
    let before = g.clone();
    assert_eq!(
        inject(&s, &mut g, 1, 3),
        Err(GenomeError::Allele { locus: 1, ix: 3 })
    );
    assert_eq!(raise_ordered(&s, &mut g, 1), Err(GenomeError::NotOrdered));
    assert_eq!(g, before);
    inject(&s, &mut g, 1, 2).unwrap();
    assert_eq!(g.genes, bee(gene(2, 2)).genes);
    assert!(g.is_identified(1));
    assert_eq!(g.identified, 2);
    for n in [1, 2] {
        assert_eq!(raise_ordered(&s, &mut g, 2), Ok(n));
        assert_eq!(g.genes[2], Gene::pure(n));
    }
    assert_eq!(raise_ordered(&s, &mut g, 2), Err(GenomeError::AtLimit));
    g.genes[2] = gene(2, 0);
    assert_eq!(raise_ordered(&s, &mut g, 2), Ok(1));
    assert_eq!(g.genes[2], Gene::pure(1));
    g.genes[0].second = 3;
    assert_eq!(g.validate(&s), Err(GenomeError::Allele { locus: 0, ix: 3 }));
    g.genes.pop();
    assert_eq!(g.validate(&s), Err(GenomeError::Length { want: 3, got: 2 }));
}
