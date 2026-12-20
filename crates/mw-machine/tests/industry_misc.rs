//! Group `industry-misc`: shard coverage and the rules of the assembly line,
//! culture, source chamber, beam cavity, server room and compartment tank.
//! Expected values come from the design table, not the module.

use mw_machine::industry_misc::{beam::*, compute::*, controllers::*, culture::*, line::*};
use mw_machine::industry_misc::{order::*, source::*, tank::*};
use serde_json::Value;
use std::collections::BTreeSet;

const GROUP: &str = "industry-misc";

fn read(rel: &str) -> Value {
    let path = format!("{}/../mw-content/data/{rel}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn entry(id: &str) -> Value {
    read(&format!("shards/{GROUP}/shard.json"))["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id)
        .unwrap_or_else(|| panic!("missing {id}"))
        .clone()
}

#[test]
fn shard_ids_equal_plan() {
    let want: BTreeSet<String> = read("shard-plan.json")[GROUP]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    let shard = read(&format!("shards/{GROUP}/shard.json"));
    assert_eq!(shard["group"], GROUP);
    let list: Vec<String> = shard["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    let have: BTreeSet<String> = list.iter().cloned().collect();
    assert_eq!(list.len(), have.len());
    assert_eq!(have, want);
    assert_eq!(want.len(), 49);
}

#[test]
fn controller_tiers_match_the_shard() {
    let all = [
        (Controller::AssemblyLine, (3, 7)),
        (Controller::Culture, (2, 4)),
        (Controller::Beam, (4, 7)),
        (Controller::Forming, (2, 6)),
        (Controller::OreComplex, (2, 6)),
        (Controller::ServerRoom, (2, 5)),
        (Controller::CompartmentTank, (1, 4)),
    ];
    for (c, (lo, hi)) in all {
        assert_eq!(c.tiers(), (lo, hi));
        assert_eq!(c.block_id(lo - 1), None);
        assert_eq!(c.block_id(hi + 1), None);
        for t in lo..=hi {
            assert_eq!(entry(&c.block_id(t).unwrap())["tier"], t);
        }
    }
}

#[test]
fn swap_mode_controllers_cover_their_processes() {
    assert_eq!(Controller::Forming.modes().len(), 4);
    assert_eq!(Controller::OreComplex.modes().len(), 3);
    assert!(ModeController::new(Controller::Beam, 4).is_none());
    let mut c = ModeController::new(Controller::Forming, 3).unwrap();
    assert_eq!(c.block_id(), "base:forming_controller_t3");
    for m in ["turn", "draw_wire", "form", "press_plate"] {
        assert!(c.set_mode(m));
        assert_eq!(c.mode(), m);
    }
    let shard_modes = &entry("base:ore_complex_controller_t2")["fields"]["modes"];
    assert_eq!(shard_modes.as_array().unwrap().len(), 3);
}

#[test]
fn a_short_segment_stalls_only_itself() {
    let mut line = Line::new(&[1, 1, 1]);
    line.segments[0].stock = 5;
    line.segments[2].stock = 5;
    for _ in 0..4 {
        line.step();
    }
    assert_eq!(line.delivered(), 0);
    assert!(line.segments[0].holds, "first segment keeps its batch");
    assert_eq!(line.segments[0].stock, 4, "and does not start a second");
    assert_eq!(line.blocker(), Some((0, Blocker::MissingInput)));
    line.segments[1].stock = 2;
    for _ in 0..5 {
        line.step();
    }
    assert_eq!(line.delivered(), 2);
}

#[test]
fn downstream_keeps_flowing_when_upstream_runs_dry() {
    let mut line = Line::new(&[1, 1]);
    line.segments[0].stock = 3;
    line.segments[1].stock = 3;
    for _ in 0..3 {
        line.step();
    }
    assert_eq!((line.delivered(), line.in_progress()), (1, 2));
    for _ in 0..3 {
        line.step();
    }
    assert_eq!((line.delivered(), line.in_progress()), (3, 0));
    assert_eq!((line.segments[0].stock, line.segments[1].stock), (0, 0));
}

#[test]
fn a_segment_holds_one_batch_at_a_time() {
    let mut line = Line::new(&[1, 1]);
    line.segments[0].stock = 10;
    for _ in 0..20 {
        line.step();
        assert!(line.in_progress() <= 2);
    }
    assert_eq!((line.delivered(), line.in_progress()), (0, 1));
    assert_eq!(line.segments[0].stock, 9);
}

#[test]
fn culture_doubles_when_fed_and_halves_when_cut() {
    let mut c = Culture::default();
    let mut samples = 1u64;
    c.seed(&mut samples).unwrap();
    assert_eq!((c.population(), samples), (1, 0));
    assert_eq!(c.seed(&mut samples), Ok(()));
    assert_eq!(samples, 0);
    let mut feed = 100u64;
    for want in [2u64, 4, 8, 16] {
        c.cycle(&mut feed, 10);
        assert_eq!(c.population(), want);
    }
    assert_eq!(feed, 60);
    for want in [8u64, 4, 2, 1, 0] {
        c.cycle(&mut feed, 100);
        assert_eq!(c.population(), want);
    }
    assert_eq!(feed, 60);
    assert_eq!(Culture::default().seed(&mut 0), Err(NoSample));
}

#[test]
fn rods_halve_in_whole_steps_and_add_up() {
    let rod = Rod {
        initial: 800,
        half_life_ms: 1000,
    };
    for (age, want) in [
        (0u64, 800u64),
        (999, 800),
        (1000, 400),
        (2500, 200),
        (3000, 100),
    ] {
        assert_eq!(rod.strength(age), want, "age {age}");
    }
    let mut ch = SourceChamber::default();
    assert!(ch.is_empty());
    ch.place(rod, 0);
    ch.place(
        Rod {
            initial: 90,
            half_life_ms: 500,
        },
        1000,
    );
    assert_eq!(ch.len(), 2);
    // at 2000: rod one 800>>2 = 200, rod two aged 1000 = 2 halvings, 90>>2 = 22.
    assert_eq!(ch.total(2000), 222);
}

#[test]
fn accelerator_tier_one_gains_50_per_second_for_30_power() {
    let a = Accelerator::T1;
    assert_eq!((a.net_per_s, a.power_per_s), (50, 30));
    let e = entry("base:accelerator_t1");
    assert_eq!(e["fields"]["net_energy_per_s"], 50);
    assert_eq!(e["fields"]["power_per_s"], 30);
    let mut cav = Cavity::new(a, None, (0, 1_000_000));
    cav.advance(10_000);
    assert_eq!((cav.energy(), cav.power_used()), (500, 300));
    let mut split = Cavity::new(a, None, (0, 1_000_000));
    for _ in 0..100 {
        split.advance(100);
    }
    assert_eq!(split, cav);
}

#[test]
fn progress_advances_only_inside_the_window() {
    // Energy is k / 20 at millisecond k (50 per second); window 100..=200.
    let mut cav = Cavity::new(Accelerator::T1, None, (100, 200));
    cav.advance(2000); // energy 100 at t = 2000 ms
    assert_eq!(cav.progress_ms(), 0);
    // Energy 100 holds from k = 2000 and 200 holds through k = 4019: 2020 ms inside.
    cav.advance(3000);
    assert_eq!(cav.progress_ms(), 2020);
}

#[test]
fn regulator_switches_between_thresholds() {
    let r = Regulator::new(10, 20).unwrap();
    assert!(Regulator::new(20, 20).is_none());
    assert!(r.next(10, false) && r.next(0, false));
    assert!(!r.next(20, true) && !r.next(99, true));
    assert!(r.next(15, true) && !r.next(15, false));
    // 50 per second is one unit per 20 ms: 20 is reached at 400 ms, then it switches off.
    let mut cav = Cavity::new(Accelerator::T1, Some(r), (0, 100));
    cav.advance(1000);
    assert!(!cav.accelerating());
    assert_eq!(cav.energy(), 20);
}

#[test]
fn rack_makes_100_per_second_and_cooling_only_stops() {
    assert_eq!(RACK_COMPUTE_PER_S, 100);
    assert_eq!(entry("base:compute_rack")["fields"]["compute_per_s"], 100);
    let mut room = ServerRoom::new(1);
    assert_eq!(room.produce(1000), 100);
    room.cooled = false;
    assert_eq!(room.produce(10_000), 0);
    room.cooled = true;
    assert_eq!(room.produce(1000), 100);
    let (mut a, mut b) = (ServerRoom::new(1), ServerRoom::new(1));
    let split: u64 = (0..30).map(|_| a.produce(7)).sum();
    assert_eq!(split, b.produce(210));
}

#[test]
fn scan_spends_compute_and_unlocks_for_good() {
    let mut un = Unlocks::default();
    let mut scan = Scan {
        recipe: "base:recipe_x".into(),
        left: 250,
    };
    assert_eq!(spend(&mut scan, 100, &mut un), 100);
    assert!(!un.has("base:recipe_x"));
    assert_eq!(spend(&mut scan, 1000, &mut un), 150);
    assert!(un.has("base:recipe_x"));
    assert_eq!(spend(&mut scan, 1000, &mut un), 0);
    assert!(un.has("base:recipe_x"));
}

#[test]
fn tier_one_cell_holds_100000_ml_of_one_fluid() {
    assert_eq!(CELL_T1_ML, 100_000);
    assert_eq!(entry("base:tank_cell_t1")["fields"]["capacity_ml"], 100_000);
    let mut t = CompartmentTank::tier1(2);
    let a = t.reserve("base:water", 60_000).unwrap();
    let b = t.reserve("base:oil", 10_000).unwrap();
    assert_ne!(a, b);
    assert_eq!(t.reserve("base:water", 50_000), Err(TankError::NoRoom));
    assert_eq!(t.reserve("base:water", 40_000), Ok(a));
    assert_eq!(t.fluid(a), Some("base:water"));
}

#[test]
fn reserved_and_held_stay_apart_and_cells_unbind() {
    let mut t = CompartmentTank::tier1(1);
    let c = t.reserve("base:water", 1000).unwrap();
    assert_eq!(t.volumes(c), Some((0, 1000)));
    assert_eq!(t.reserve("base:oil", 1), Err(TankError::NoRoom));
    t.fill(c, 600).unwrap();
    assert_eq!(t.volumes(c), Some((600, 400)));
    assert_eq!(t.fill(c, 401), Err(TankError::Short));
    t.fill(c, 400).unwrap();
    assert_eq!(t.drain(c, 1001), Err(TankError::Short));
    t.drain(c, 1000).unwrap();
    assert_eq!(t.fluid(c), None);
    assert_eq!(t.reserve("base:oil", 5), Ok(c));
    assert_eq!(t.fluid(c), Some("base:oil"));
}

#[test]
fn order_preview_counts_batches() {
    let b = BatchFigures {
        items: 4,
        ms: 3000,
        peak_power: 120,
        energy: 50,
    };
    let p = preview(10, b).unwrap();
    assert_eq!((p.batches, p.first_batch_ms, p.total_ms), (3, 3000, 9000));
    assert_eq!((p.peak_power, p.energy), (120, 150));
    assert_eq!(preview(1, BatchFigures { items: 0, ..b }), None);
}
