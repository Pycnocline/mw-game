//! 封印区后期组验收：读分片，驱动 `world_gated_realm_later`。期望值按 Issue 说明列手工推导。
mod world_later_support;
use mw_gates::world_gated_realm_later::*;
use mw_gates::{Trial, TrialState};
use world_later_support::*;

const G: &str = "world-gated-realm-later";

fn unsealed(zone: u8, at: u64) -> TrialState {
    let t = Trial::for_zone(zone).unwrap();
    let mut s = TrialState::default();
    s.deliver(&t, at, t.need);
    s
}

#[test]
fn shard_matches_plan() {
    assert_eq!(shard_ids(G), plan_ids(G));
    assert_eq!(shard_ids(G).len(), 19);
    assert!(has_readme(G));
    assert_eq!(
        (
            kind_count(G, "item"),
            kind_count(G, "block"),
            kind_count(G, "trigger")
        ),
        (13, 4, 2)
    );
}

#[test]
fn stele_lights_one_facet_per_unsealed_zone() {
    let states = [unsealed(1, 10), TrialState::default(), unsealed(3, 20)];
    let f = stele_facets(&states);
    assert_eq!(f.iter().filter(|x| x.lit).count(), 2);
    assert!(f[0].lit && !f[1].lit && f[2].lit && !f[5].lit);
    assert_eq!(f[5].zone, 6);
    assert_eq!(stele_facets(&[]).iter().filter(|x| x.lit).count(), 0);
}

#[test]
fn trophies_follow_unsealing() {
    assert!(!first_unseal_trophy(&[TrialState::default()]));
    let mut states = vec![unsealed(1, 1000)];
    assert!(first_unseal_trophy(&states));
    assert_eq!(all_unsealed_trophy(&states), None);
    for z in 2..=6u8 {
        states.push(unsealed(z, 1000 * u64::from(z)));
    }
    assert_eq!(
        all_unsealed_trophy(&states),
        Some([1000, 2000, 3000, 4000, 5000, 6000])
    );
}

#[test]
fn memorial_records_unseal_time_and_window_total() {
    assert_eq!(memorial_id(3).as_deref(), Some("base:realm_trophy_3"));
    assert_eq!(memorial_id(7), None);
    assert_eq!(memorial(&TrialState::default(), 0), None);
    // 第 1 区规定 60：交付 60 的当刻解封，窗口累计为 60。
    let m = memorial(&unsealed(1, 4000), 60).unwrap();
    assert_eq!((m.unlocked_ms, m.reached), (4000, 60));
}

#[test]
fn realm_map_lists_six_zones_with_requirements() {
    let m = realm_map(&[unsealed(1, 5)]);
    assert_eq!(m.len(), 6);
    assert!(m[0].unlocked && !m[1].unlocked);
    assert_eq!((m[0].need, m[0].window_ms), (60, 300_000));
    assert_eq!(m[5].zone, 6);
}

#[test]
fn record_panel_keeps_the_best_window_total() {
    let mut p = RecordPanel::default();
    assert!(p.observe(40));
    assert!(!p.observe(25));
    assert!(!p.observe(40));
    assert!(p.observe(61));
    assert_eq!(p.best(), 61);
}

#[test]
fn activator_is_one_shot() {
    let mut e = Entrance::default();
    assert!(!e.is_open());
    assert!(e.activate());
    assert!(e.is_open());
    assert!(!e.activate());
    assert!(e.is_open());
    assert_eq!(ACTIVATOR_ENERGY_LEVEL, 3);
}
