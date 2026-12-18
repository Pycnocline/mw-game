mod common;
use common::*;
use mw_crops::*;
use mw_genome::{Dec, Enc, EnvMiss, SeqRoller};

fn env() -> PlotEnv<'static> {
    PlotEnv {
        climate: TEMPERATE,
        watered: true,
        below2: None,
    }
}

#[test]
fn traits_thresholds_and_pacing() {
    assert_eq!(
        [1499, 1500, 6999, 7000, 8999, 9000].map(drift),
        [-1, 0, 0, 1, 1, 2]
    );
    let a = Traits {
        growth: 6,
        fruit: 15,
        resist: 0,
    };
    let b = Traits { growth: 9, ..a };
    assert_eq!(
        inherit_traits(a, b, &mut SeqRoller::new(&[8000, 9500, 1499])),
        Traits { growth: 8, ..a }
    );
    assert_eq!(stage_ms(60_000, 8, 100), 42_858);
    assert_eq!(stage_ms(60_000, 8, 150), 64_287);
    assert_eq!(stage_ms(60_000, 0, 100), 60_000);
    assert_eq!(tol_bonus(15), 3);
    assert_eq!(nutrient_per_stage(8), 2);
    assert_eq!(yield_percent(10), 180);
}

#[test]
fn timed_harvest_and_low_soil_are_partition_independent() {
    let t = table();
    for parts in [1, 12] {
        let mut plot = Plot::plant(0, SEED, 0);
        let mut soil = Soil { nutrient: 25 };
        let mut events = Vec::new();
        for i in 1..=parts {
            events.extend(plot.advance_to(514_296 * i / parts, &t, &mut soil, &env(), 100, true));
            if i == 5 {
                let mut e = Enc::new();
                plot.encode(&mut e);
                soil.encode(&mut e);
                let bytes = e.finish();
                let mut d = Dec::new(&bytes);
                plot = Plot::decode(&mut d).unwrap();
                soil = Soil::decode(&mut d).unwrap();
                d.finish().unwrap();
            }
        }
        assert_eq!(
            events,
            [
                PlotEvent::Harvest {
                    at_ms: 171432,
                    items: 2,
                    discarded: 0
                },
                PlotEvent::Harvest {
                    at_ms: 342864,
                    items: 3,
                    discarded: 0
                },
                PlotEvent::Harvest {
                    at_ms: 514296,
                    items: 3,
                    discarded: 0
                },
                PlotEvent::Blocked {
                    at_ms: 514296,
                    why: Block::Nutrient { need: 2, have: 1 }
                },
            ]
        );
        assert_eq!(plot.remainder(), 10_000);
        assert_eq!(soil.nutrient, 1);
        assert!(plot
            .advance_to(600000, &t, &mut soil, &env(), 100, true)
            .is_empty());
    }
}

#[test]
fn pace_only_changes_new_stages_and_manual_harvest_waits() {
    let t = table();
    let mut plot = Plot::plant(0, SEED, 0);
    let mut soil = Soil { nutrient: 25 };
    plot.advance_to(10_000, &t, &mut soil, &env(), 150, false);
    assert_eq!(
        plot.state(),
        PlotState::Growing {
            stage: 1,
            due_ms: 64287
        }
    );
    plot.advance_to(64287, &t, &mut soil, &env(), 100, false);
    assert_eq!(
        plot.state(),
        PlotState::Growing {
            stage: 2,
            due_ms: 107145
        }
    );
    assert_eq!(plot.harvest(64287, &t, &mut soil, &env(), 100), None);
    assert!(plot
        .advance_to(500000, &t, &mut soil, &env(), 100, false)
        .is_empty());
    assert_eq!(plot.state(), PlotState::Mature);
    assert_eq!(
        plot.harvest(500000, &t, &mut soil, &env(), 100),
        Some(PlotEvent::Harvest {
            at_ms: 500000,
            items: 2,
            discarded: 0
        })
    );
    assert_eq!(
        plot.state(),
        PlotState::Growing {
            stage: 1,
            due_ms: 542858
        }
    );
}

#[test]
fn substrate_only_on_first_stage_and_caps_each_plant() {
    let t = table();
    let mut plot = Plot::plant(t.index("ore_iron").unwrap(), SEED, 0);
    let mut soil = Soil { nutrient: 25 };
    let ore = PlotEnv {
        below2: Some("base:ore_iron"),
        ..env()
    };
    plot.advance_to(1, &t, &mut soil, &ore, 100, true);
    assert_eq!(
        plot.advance_to(180000, &t, &mut soil, &env(), 100, true),
        [
            PlotEvent::Harvest {
                at_ms: 171432,
                items: 1,
                discarded: 8000
            },
            PlotEvent::Blocked {
                at_ms: 171432,
                why: Block::Substrate("base:ore_iron".into())
            }
        ]
    );
    assert_eq!(plot.remainder(), 0);
    plot.advance_to(190000, &t, &mut soil, &ore, 100, true);
    assert_eq!(
        plot.state(),
        PlotState::Growing {
            stage: 1,
            due_ms: 232858
        }
    );
}

#[test]
fn resistance_and_tending_do_not_consume_on_failure() {
    let t = table();
    let cold = PlotEnv {
        climate: TEMPERATE.shifted(-2, 0),
        watered: false,
        ..env()
    };
    let mut plot = Plot::plant(0, SEED, 0);
    let mut soil = Soil { nutrient: 24 };
    plot.advance_to(0, &t, &mut soil, &cold, 100, true);
    assert_eq!(
        plot.state(),
        PlotState::Blocked(Block::Climate(vec![EnvMiss::TempLow(1)]))
    );
    let mut plot = Plot::plant(0, Traits { resist: 10, ..SEED }, 0);
    plot.advance_to(0, &t, &mut soil, &cold, 100, true);
    assert_eq!(plot.state(), PlotState::Blocked(Block::Dry));
    let mut fert = 120;
    assert!(soil.tend(&mut fert));
    assert_eq!((soil.nutrient, fert), (49, 90));
    soil.nutrient = 25;
    assert!(!soil.tend(&mut fert));
    assert_eq!((soil.nutrient, fert), (25, 90));
    plot.advance_to(
        10,
        &t,
        &mut soil,
        &PlotEnv {
            watered: true,
            ..cold
        },
        100,
        true,
    );
    assert_eq!(
        plot.state(),
        PlotState::Growing {
            stage: 1,
            due_ms: 42868
        }
    );
}
