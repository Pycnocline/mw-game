use super::*;
use mw_runtime::local::Interval;
use mw_runtime::Coord;
use mw_world::WorldEvent;

#[derive(Default)]
struct Fake {
    strays: Vec<Stray>,
    spawned: Vec<String>,
    dropped: Vec<(String, u32)>,
    auto: bool,
}

impl PastureHost for Fake {
    fn loaded(&self, _: PenPos) -> bool {
        true
    }
    fn seed(&self) -> u64 {
        0
    }
    fn cell(&self, _: PenPos) -> Option<crate::host::Cell> {
        None
    }
    fn strays(&self) -> Vec<Stray> {
        self.strays.clone()
    }
    fn spawn(&mut self, species: &str, _: [Coord; 3]) -> Option<u64> {
        self.spawned.push(species.into());
        Some(500 + self.spawned.len() as u64)
    }
    fn drop_item(&mut self, _: PenPos, item: &str, n: u32) {
        self.dropped.push((item.into(), n));
    }
    fn auto_collect(&self) -> bool {
        self.auto
    }
}

const POS: PenPos = [3, 4, 5];

fn cow(id: u64) -> Stray {
    Stray {
        id,
        species: ANIMAL_DAIRY_KIND.into(),
        pos_mm: [3_500, 4_000, 5_500],
    }
}

fn run(host: &mut HusbandryHost, fake: &mut Fake, from: u64, to: u64) {
    host.step(to, &[], Interval { from, to }, fake);
}

#[test]
fn feeding_binds_produces_and_collects_in_order() {
    let mut host = HusbandryHost::new();
    let mut fake = Fake {
        strays: vec![cow(1), cow(2)],
        ..Fake::default()
    };
    assert_eq!(host.feed(POS, 0, &mut fake), TroughUse::Fed);
    run(&mut host, &mut fake, 0, 1);
    assert_eq!(host.pasture().pen(POS).unwrap().actors.len(), 2);
    run(&mut host, &mut fake, 1, 40_000);
    let produced = host.pasture().pen(POS).unwrap().produced.clone();
    assert!(produced.get("milk").copied().unwrap_or(0) >= 1);
    let TroughUse::Took(items) = host.use_idle(POS, 40_000) else {
        panic!("应取到产出");
    };
    assert!(items.iter().any(|(k, _)| k == "milk"));
    assert_eq!(host.use_idle(POS, 40_000), TroughUse::Idle);
}

#[test]
fn idle_use_on_a_fresh_trough_creates_the_pen_and_does_nothing() {
    let mut host = HusbandryHost::new();
    assert_eq!(host.use_idle(POS, 0), TroughUse::Idle);
    assert!(host.pasture().pen(POS).unwrap().trough.0.is_empty());
}

#[test]
fn auto_collect_drops_above_the_trough_and_break_returns_leftovers() {
    let mut host = HusbandryHost::new();
    let mut fake = Fake {
        strays: vec![cow(1)],
        auto: true,
        ..Fake::default()
    };
    host.feed(POS, 0, &mut fake);
    run(&mut host, &mut fake, 0, 0);
    run(&mut host, &mut fake, 0, 30_000);
    assert!(fake.dropped.iter().any(|(k, _)| k == "milk"));
    fake.auto = false;
    host.feed(POS, 30_000, &mut fake);
    run(&mut host, &mut fake, 30_000, 60_000);
    let left = host.break_trough(POS);
    assert!(!left.is_empty());
    assert!(host.is_empty());
    assert!(host.break_trough(POS).is_empty());
}

#[test]
fn save_and_load_roundtrip_and_step_is_split_invariant() {
    let make = || {
        let mut host = HusbandryHost::new();
        let mut fake = Fake {
            strays: vec![cow(1)],
            ..Fake::default()
        };
        host.feed(POS, 0, &mut fake);
        run(&mut host, &mut fake, 0, 0);
        (host, fake)
    };
    let (mut whole, mut f1) = make();
    run(&mut whole, &mut f1, 0, 50_000);
    let (mut split, mut f2) = make();
    for t in (1..=50).map(|i| i * 1_000) {
        run(&mut split, &mut f2, t - 1_000, t);
    }
    assert_eq!(whole.save(), split.save());
    let mut back = HusbandryHost::new();
    back.load(Some(&whole.save()), None).unwrap();
    assert_eq!(back.save(), whole.save());
}

#[test]
fn loaded_chunks_are_rechecked_without_elapsed_time() {
    let mut host = HusbandryHost::new();
    let mut fake = Fake::default();
    host.feed(POS, 0, &mut fake);
    host.step(0, &[], Interval { from: 0, to: 0 }, &mut fake);
    let chunk = mw_world::BlockPos::new(3, 4, 5).chunk();
    let checked = host.step(
        0,
        &[WorldEvent::ChunkLoaded(chunk)],
        Interval { from: 0, to: 0 },
        &mut fake,
    );
    assert!(checked);
}

#[test]
fn bad_domain_bytes_are_rejected() {
    let mut host = HusbandryHost::new();
    assert!(host.load(Some(&[1, 2]), None).is_err());
}

#[test]
fn two_cows_and_two_feedings_can_breed() {
    let mut host = HusbandryHost::new();
    let mut fake = Fake {
        strays: vec![cow(1), cow(2)],
        ..Fake::default()
    };
    host.feed(POS, 0, &mut fake);
    host.feed(POS, 0, &mut fake);
    run(&mut host, &mut fake, 0, 1_000);
    run(&mut host, &mut fake, 1_000, 2_000);
    assert_eq!(host.use_idle(POS, 2_000), TroughUse::Bred);
}
