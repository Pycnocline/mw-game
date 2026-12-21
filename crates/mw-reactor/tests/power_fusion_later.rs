//! 聚变后期内容玩法验收：读分片，驱动 `power_fusion_later`。
//! 期望值取自 Issue 说明列（磁体 5/6/7 级、同级线圈）并手工推导，不取自被测实现。

use mw_content::{coverage, load_shard, shard_plan, Shard};
use mw_reactor::power_fusion::RING_SPECS;
use mw_reactor::power_fusion_later::*;

const GROUP: &str = "power-fusion-later";

fn shard() -> Shard {
    let path = format!(
        "{}/../mw-content/data/shards/{GROUP}/shard.json",
        env!("CARGO_MANIFEST_DIR")
    );
    load_shard(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn entry<'a>(s: &'a Shard, id: &str) -> &'a mw_content::ShardEntry {
    s.entries.iter().find(|e| e.id == id).unwrap()
}

#[test]
fn shard_covers_plan_exactly() {
    let s = shard();
    let cov = coverage(&s, &shard_plan(GROUP).unwrap());
    assert!(cov.missing.is_empty(), "{:?}", cov.missing);
    assert!(cov.extra.is_empty(), "{:?}", cov.extra);
    assert_eq!(s.entries.len(), 8);
    assert!(s.entries.iter().all(|e| !e.provisional));
}

#[test]
fn shard_tiers_match_issue_table() {
    let s = shard();
    for t in [5u8, 6, 7] {
        let m = entry(&s, &format!("base:fusion_magnet_t{t}"));
        assert_eq!(m.tier, Some(t));
        assert_eq!(m.fields["ring_tier"].as_u64(), Some(u64::from(t)));
        let c = entry(&s, &format!("base:superconductor_coil_t{t}"));
        assert_eq!(c.tier, Some(t));
        assert_eq!(m.fields["made_from"].as_str().unwrap(), c.id);
    }
    assert_eq!(entry(&s, "base:plasma_turbine_casing_t5").tier, Some(5));
    assert_eq!(entry(&s, "base:coolant_loop_fluid").kind, "fluid");
}

#[test]
fn ids_parse_only_listed_tiers() {
    assert_eq!(magnet_tier("base:fusion_magnet_t5"), Some(5));
    assert_eq!(magnet_tier("fusion_magnet_t7"), Some(7));
    assert_eq!(magnet_tier("fusion_magnet_t4"), None);
    assert_eq!(magnet_tier("fusion_magnet_t8"), None);
    assert_eq!(coil_tier("base:superconductor_coil_t6"), Some(6));
    assert_eq!(coil_tier("superconductor_coil_t3"), None);
    assert_eq!(
        turbine_casing_tier("base:plasma_turbine_casing_t5"),
        Some(5)
    );
    assert_eq!(turbine_casing_tier("plasma_turbine_casing_t6"), None);
}

#[test]
fn magnet_is_made_from_same_tier_coil() {
    assert_eq!(coil_id_for_magnet(5), Some("base:superconductor_coil_t5"));
    assert_eq!(coil_id_for_magnet(6), Some("base:superconductor_coil_t6"));
    assert_eq!(coil_id_for_magnet(7), Some("base:superconductor_coil_t7"));
    assert_eq!(coil_id_for_magnet(4), None);
}

#[test]
fn each_ring_generation_wants_its_own_magnet() {
    let want = [
        "base:fusion_magnet_t5",
        "base:fusion_magnet_t6",
        "base:fusion_magnet_t7",
    ];
    for (spec, magnet) in RING_SPECS.iter().zip(want) {
        assert_eq!(magnet_id_for_ring(spec.id), Some(magnet));
        assert_eq!(check_ring_magnets(*spec, &[magnet, magnet]), Ok(()));
    }
    assert_eq!(magnet_id_for_ring("base:fusion_ring_controller_t4"), None);
}

#[test]
fn ring_rejects_mixed_missing_and_foreign_magnets() {
    let t6 = RING_SPECS[1];
    assert_eq!(check_ring_magnets(t6, &[]), Err(MagnetError::NoMagnets));
    assert_eq!(
        check_ring_magnets(t6, &["fusion_magnet_t6", "fusion_magnet_t5"]),
        Err(MagnetError::WrongTier(5))
    );
    assert_eq!(
        check_ring_magnets(t6, &["base:cable_t5"]),
        Err(MagnetError::NotAMagnet("base:cable_t5".into()))
    );
}

#[test]
fn casing_fits_only_level_five_turbine() {
    assert!(casing_fits_turbine("base:plasma_turbine_casing_t5", 5));
    assert!(!casing_fits_turbine("base:plasma_turbine_casing_t5", 6));
    assert!(!casing_fits_turbine("base:fusion_magnet_t5", 5));
}
