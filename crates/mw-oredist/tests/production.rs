use mw_oredist::{builtin_tables, extractor::*, names, orbital::*, rig::*, wrr_sequence};

#[test]
fn smooth_proportions() {
    assert_eq!(wrr_sequence(&[7, 2, 1], 10), [0, 0, 1, 0, 0, 2, 0, 0, 1, 0]);
    assert_eq!(wrr_sequence(&[3, 1], 4), [0, 0, 1, 0]);
    assert!(wrr_sequence(&[], 10).is_empty());
    for a in 0..9 {
        for b in 0..9 {
            for c in 0..9 {
                let weights = [a, b, c];
                let seq = wrr_sequence(&weights, (a + b + c) as usize);
                for (i, w) in weights.iter().enumerate() {
                    assert_eq!(seq.iter().filter(|&&j| j == i).count(), *w as usize);
                }
            }
        }
    }
}

#[test]
fn orbital_changes_only_after_arrival() {
    let kind = |name: &str, range, weight| ClumpType {
        name: name.to_owned(),
        range,
        weight,
        comp: vec![],
    };
    let t = [kind("P", (10, 40), 3), kind("Q", (25, 60), 1)];
    let trips = schedule(&t, 30, &[], 320000);
    assert_eq!(trip_ms(30), 80000);
    assert_eq!(
        trips.iter().map(|x| x.kind).collect::<Vec<_>>(),
        [0, 0, 1, 0]
    );
    assert_eq!(
        trips.iter().map(|x| x.end_ms).collect::<Vec<_>>(),
        [80000, 160000, 240000, 320000]
    );
    let blocks = |id| {
        trips
            .iter()
            .filter(|t| t.kind == id)
            .map(|t| t.blocks)
            .sum::<u32>()
    };
    assert_eq!((blocks(0), blocks(1), drill_bits_milli(4)), (192, 64, 500));
    let changed = schedule(&t, 30, &[(100000, 50)], 320000);
    assert_eq!(changed[..2], trips[..2]);
    assert_eq!(
        changed[2],
        Trip {
            kind: 1,
            start_ms: 160000,
            end_ms: 280000,
            blocks: 64
        }
    );
    assert_eq!(changed.len(), 3);
    let reset = schedule(&t, 30, &[(160000, 31)], 242000);
    assert_eq!(reset[2].kind, 0);
    let idle = schedule(&t, 90, &[(100, 30)], 80100);
    assert_eq!(idle[0].start_ms, 100);
}

#[test]
fn gas_orbit_only_at_confirmed_sites() {
    for region in ["home", "near", "far", "belt"] {
        assert!(siphon(region, 1).is_none());
    }
    for region in ["deep", "reef"] {
        for (i, id) in [names::GAS, names::NEAR, names::FAR, names::DEEP]
            .iter()
            .enumerate()
        {
            assert_eq!(siphon(region, i as u8 + 1), Some((*id, 400 << i)));
        }
        assert_eq!(siphon(region, 0), None);
        assert_eq!(siphon(region, 5), None);
    }
    let all = builtin_tables().unwrap();
    let c = &all[5].clumps;
    for d in 1..=100 {
        assert_eq!(schedule(c, d, &[], trip_ms(d)).len(), 1);
    }
}

#[test]
fn surveyed_only_and_medium_carry() {
    let part = |id: &str, w| (id.to_owned(), w);
    let x = vec![part("甲", 6), part("乙", 3), part("丙", 1)];
    let y = vec![part("丁", 5), part("甲", 5)];
    let kinds = [
        DepKind {
            name: "X".into(),
            comp: x.clone(),
        },
        DepKind {
            name: "Y".into(),
            comp: y,
        },
    ];
    assert_eq!(round(&kinds, &[true, false], None), x);
    assert_eq!(round(&kinds, &[true, false], Some("丁")), x);
    let both = |n| vec![part("甲", 11), part("乙", 3), part("丙", 1), part("丁", n)];
    assert_eq!(round(&kinds, &[true, true], None), both(5));
    assert_eq!(round(&kinds, &[true, true], Some("丁")), both(10));
    let first = blocks_by(6, 25000);
    let all = blocks_by(6, 50000);
    assert_eq!((first, all, blocks_by(7, 25000)), (12, 25, 25));
    assert_eq!((medium_milli(first), medium_milli(all)), (1200, 2500));
    assert_eq!(medium_milli(first) + medium_milli(all - first), 2500);
}

#[test]
fn rig_timeline_and_resume() {
    use Ev::*;
    let c = cfg(2);
    let counts = [2, 0, 3];
    let expected = [
        (2000, Enter(1)),
        (3000, Mined(1, 0)),
        (4000, Mined(1, 1)),
        (6000, Enter(2)),
        (8000, Enter(3)),
        (9000, Mined(3, 0)),
        (10000, Mined(3, 1)),
        (11000, Mined(3, 2)),
    ];
    assert_eq!(timeline(&c, &counts), expected);
    let mut run = Run::new(&c, &counts).unwrap();
    assert_eq!(run.advance(5000), expected[..3]);
    assert_eq!(
        (run.pending(), run.phase_ms(), run.mined()),
        (Some(Enter(2)), 1000, 2)
    );
    let mut restored = Run::decode(&run.encode()).unwrap();
    assert_eq!(restored.advance(10000), expected[3..]);
    assert_eq!(
        (
            restored.elapsed_ms(),
            restored.mined(),
            restored.fluid_remainder()
        ),
        (11000, 5, 30)
    );
    assert_eq!(drill_fluid_micro(5), 30);
    let skip = timeline(&c, &[2, 0, 2]);
    assert_eq!(skip.len(), 7);
    assert_eq!(skip.last(), Some(&(10000, Mined(3, 1))));
    let mut cells = vec![[1, 0], [0, 2], [0, 1]];
    order_cells(&mut cells);
    assert_eq!(cells, [[0, 1], [0, 2], [1, 0]]);
    for (tier, radius, ms) in [(2, 4, 1000), (4, 8, 500), (6, 16, 250)] {
        let c = cfg(tier);
        assert_eq!((c.radius, c.block_ms, c.enter_ms), (radius, ms, 2000));
        let mut run = Run::new(&c, &[0, 1, 0, 22, 0, 0]).unwrap();
        let mut events = vec![];
        while run.pending().is_some() {
            events.extend(run.advance(125));
            let encoded = run.encode();
            assert!(Run::decode(&encoded[..encoded.len() - 1]).is_none());
            let reloaded = Run::decode(&encoded).unwrap();
            assert_eq!(reloaded, run);
            run = reloaded;
        }
        assert_eq!(events, timeline(&c, &[0, 1, 0, 22, 0, 0]));
        assert_eq!(run.fluid_remainder(), 18);
    }
}
