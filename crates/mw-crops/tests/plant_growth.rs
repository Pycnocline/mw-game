mod common;
use common::*;
use mw_crops::bio_cls_tool_later::{probe, StallCause};
use mw_crops::*;
use mw_genome::{purpose, Dec, Enc, EnvMiss};
use std::collections::HashSet;

fn env(watered: bool) -> PlotEnv<'static> {
    PlotEnv {
        climate: TEMPERATE,
        watered,
        below2: None,
    }
}
fn due_of(plot: &Plot) -> u64 {
    match plot.state() {
        PlotState::Growing { due_ms, .. } => due_ms,
        other => panic!("unexpected {other:?}"),
    }
}
fn step_lit(
    plot: &mut Plot,
    now: u64,
    t: &CropTable,
    soil: &mut Soil,
    lit: bool,
) -> Vec<PlotEvent> {
    plot.advance_field(now, t, soil, &env(true), lit, |a| (true, a), |_, _| 100)
}

#[test]
fn purpose_constants_and_random_helpers_are_deterministic() {
    let ids = [
        PURPOSE_CROP_PACING,
        PURPOSE_SAPLING_PACING,
        PURPOSE_WILD_PACING,
        PURPOSE_COMPOST_BOOST,
        PURPOSE_HARVEST_SEED,
        PURPOSE_WILD_HEIGHT,
        PURPOSE_TREE_VARIATION,
    ];
    let uniq: HashSet<u32> = ids.into_iter().collect();
    assert_eq!(uniq.len(), ids.len());
    assert!(ids
        .iter()
        .all(|&id| id & 0xff00_0000 == purpose::CROPS && (id & 0xffff) > 10));

    let s1 = pos_subject(10, 64, -5);
    assert_eq!(s1, pos_subject(10, 64, -5));
    assert_ne!(s1, pos_subject(11, 64, -5));
    assert_ne!(s1, pos_subject(-5, 64, 10));
    assert_eq!(jitter_percent(7, s1, 0, PURPOSE_CROP_PACING, 120, 80), 120);
    assert_eq!(jitter_percent(7, s1, 0, PURPOSE_CROP_PACING, 95, 95), 95);

    let pcts: HashSet<u32> = (0..400)
        .map(|ev| {
            let p = jitter_percent(42, s1, ev, PURPOSE_CROP_PACING, 80, 120);
            assert!((80..=120).contains(&p));
            p
        })
        .collect();
    assert!(pcts.len() > 25);
    let dur = jittered_duration(10_000, 42, s1, 3, PURPOSE_CROP_PACING, 80, 120);
    assert!((8_000..=12_000).contains(&dur));
    let zero = jittered_duration(0, 42, s1, 3, PURPOSE_CROP_PACING, 80, 120);
    let sat = jittered_duration(u64::MAX, 42, s1, 3, PURPOSE_CROP_PACING, 200, 200);
    assert_eq!((zero, sat), (1, u64::MAX));

    for ev in 0..200 {
        assert!(!roll_chance(9, 1, ev, PURPOSE_HARVEST_SEED, 0));
        assert!(roll_chance(9, 1, ev, PURPOSE_HARVEST_SEED, 1000));
        assert!(roll_chance(9, 1, ev, PURPOSE_HARVEST_SEED, 1500));
    }
    let hits = (0..4_000)
        .filter(|&e| roll_chance(13, 99, e, PURPOSE_HARVEST_SEED, 250))
        .count();
    assert!((850..=1_150).contains(&hits), "hits={hits}");
}

#[test]
fn block_dark_codec_and_legacy_tags_round_trip() {
    let t = table();
    let legacy = [
        (
            0u8,
            PlotState::Growing {
                stage: 1,
                due_ms: 50,
            },
        ),
        (
            1,
            PlotState::Blocked(Block::Substrate("base:ore_iron".into())),
        ),
        (
            2,
            PlotState::Blocked(Block::Climate(vec![EnvMiss::TempLow(2)])),
        ),
        (3, PlotState::Blocked(Block::Dry)),
        (4, PlotState::Blocked(Block::Nutrient { need: 3, have: 1 })),
    ];
    for (tag, expected) in legacy {
        let mut e = Enc::new();
        e.u8(1)
            .u16(0)
            .u8(2)
            .u8(2)
            .u8(2)
            .u8(1)
            .u64(50)
            .u8(0)
            .u32(0)
            .u8(tag);
        if tag == 1 {
            e.str("base:ore_iron");
        } else if tag == 2 {
            e.u8(1).u8(0).u8(2);
        } else if tag == 4 {
            e.u32(3).u32(1);
        }
        let raw = e.finish();
        let mut d = Dec::new(&raw);
        assert_eq!(Plot::decode(&mut d).unwrap().state(), expected);
        d.finish().unwrap();
    }
    let mut plot = Plot::plant(0, SEED, 50);
    let mut soil = Soil { nutrient: 25 };
    let ev = step_lit(&mut plot, 50, &t, &mut soil, false);
    assert_eq!(
        ev,
        [PlotEvent::Blocked {
            at_ms: 50,
            why: Block::Dark
        }]
    );
    assert_eq!(soil.nutrient, 25);
    let cause = probe(25, true, None, 2, Some(&Block::Dark)).stalled;
    assert_eq!(cause, Some(StallCause::Dark));
    let mut e = Enc::new();
    plot.encode(&mut e);
    let bytes = e.finish();
    assert_eq!(bytes.last().copied(), Some(5));
    let mut d = Dec::new(&bytes);
    assert_eq!(Plot::decode(&mut d).unwrap(), plot);
    d.finish().unwrap();
}

#[test]
fn advance_field_light_pause_resume_and_partition_independence() {
    let t = table();
    let subject = pos_subject(4, 65, -2);
    let pace_fn = |stage: u8, at_ms: u64| {
        if stage == 1 {
            0
        } else {
            let ev = u64::from(stage) ^ at_ms;
            jitter_percent(77, subject, ev, PURPOSE_CROP_PACING, 75, 130)
        }
    };
    let rain_fn = |at: u64| {
        let cycle = at % 100_000;
        if cycle < 60_000 {
            (true, at + (59_999 - cycle))
        } else {
            (false, at + (99_999 - cycle))
        }
    };
    let dry_env = env(false);
    let run = |steps: &[(u64, bool)]| {
        let mut plot = Plot::plant(0, SEED, 0);
        let mut soil = Soil { nutrient: 50 };
        let mut events = Vec::new();
        for &(now, lit) in steps {
            events.extend(plot.advance_field(now, &t, &mut soil, &dry_env, lit, rain_fn, pace_fn));
        }
        (plot, soil, events)
    };
    let once = run(&[
        (2_000, false),
        (2_200, true),
        (3_000, false),
        (300_000, true),
    ]);
    let split = run(&[
        (500, false),
        (2_000, false),
        (2_100, true),
        (2_200, true),
        (2_500, false),
        (3_000, false),
        (10_000, true),
        (50_000, true),
        (120_000, true),
        (300_000, true),
    ]);
    assert_eq!(once, split);
    assert_eq!(once.0.state(), PlotState::Mature);
    assert!(once.2.contains(&PlotEvent::Blocked {
        at_ms: 0,
        why: Block::Dark
    }));
    assert_eq!(once.1.nutrient, 50 - 4 * nutrient_per_stage(SEED.growth));

    // 生长途中变暗不回退，到期后停在阶段 2 待开长并阻塞为 Dark，不扣下一阶段养分。
    let mut plot = Plot::plant(0, SEED, 0);
    let mut soil = Soil { nutrient: 25 };
    step_lit(&mut plot, 10, &t, &mut soil, true);
    let due = due_of(&plot);
    let spent = 25 - soil.nutrient;
    assert!(step_lit(&mut plot, due - 1, &t, &mut soil, false).is_empty());
    assert_eq!(
        plot.state(),
        PlotState::Growing {
            stage: 1,
            due_ms: due
        }
    );
    let ev = step_lit(&mut plot, due + 100, &t, &mut soil, false);
    assert_eq!(
        ev,
        [PlotEvent::Blocked {
            at_ms: due,
            why: Block::Dark
        }]
    );
    assert_eq!((plot.started_stage(), 25 - soil.nutrient), (1, spent));
    assert!(step_lit(&mut plot, due + 100, &t, &mut soil, true).is_empty());
    assert!(matches!(plot.state(), PlotState::Growing { stage: 2, .. }));
}

#[test]
fn apply_compost_boost_shortens_advances_and_rejects_invalid_states() {
    let t = table();
    let mut plot = Plot::plant(0, SEED, 0);
    let mut soil = Soil { nutrient: 25 };
    assert_eq!(
        plot.apply_compost_boost(0, &t, false),
        CompostResult::NotApplicable
    );
    step_lit(&mut plot, 0, &t, &mut soil, false);
    assert_eq!(
        plot.apply_compost_boost(0, &t, true),
        CompostResult::NotApplicable
    );

    step_lit(&mut plot, 0, &t, &mut soil, true);
    let due = due_of(&plot);
    let half = (due - 1_000).div_ceil(2);
    assert_eq!(
        plot.apply_compost_boost(1_000, &t, false),
        CompostResult::Shortened(half)
    );
    let new_due = due_of(&plot);
    assert_eq!(new_due, due - half);
    assert_eq!(
        plot.apply_compost_boost(new_due, &t, false),
        CompostResult::NotApplicable
    );
    assert_eq!(
        plot.apply_compost_boost(new_due - 1, &t, false),
        CompostResult::Shortened(1)
    );
    assert_eq!(
        plot.state(),
        PlotState::Growing {
            stage: 1,
            due_ms: new_due - 1
        }
    );

    let mut now = new_due - 1;
    for stage in 3..=t.defs[0].stages {
        step_lit(&mut plot, now, &t, &mut soil, true);
        assert_eq!(
            plot.apply_compost_boost(now, &t, true),
            CompostResult::AdvancedStage
        );
        assert_eq!(plot.state(), PlotState::Growing { stage, due_ms: now });
        now += 10;
    }
    step_lit(&mut plot, now, &t, &mut soil, true);
    assert_eq!(
        plot.apply_compost_boost(now, &t, true),
        CompostResult::AdvancedStage
    );
    assert_eq!(plot.state(), PlotState::Mature);
    assert_eq!(
        plot.apply_compost_boost(now, &t, true),
        CompostResult::NotApplicable
    );
}
