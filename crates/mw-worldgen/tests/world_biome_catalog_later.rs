//! 地貌带后期内容组玩法验收：读分片，驱动 `world_biome_catalog_later`。期望值按 Issue 说明列手工推导。

use mw_worldgen::climate::Biome;
use mw_worldgen::world_biome_catalog_later::*;
use std::collections::BTreeSet;

fn shard_path(name: &str) -> String {
    format!("{}/../mw-content/data/{name}", env!("CARGO_MANIFEST_DIR"))
}

fn ids(text: &str) -> BTreeSet<String> {
    text.split("\"id\": \"")
        .skip(1)
        .map(|s| s[..s.find('"').unwrap()].to_owned())
        .collect()
}

fn plan(text: &str, group: &str) -> BTreeSet<String> {
    let rest = &text[text.find(&format!("\"{group}\": [")).unwrap()..];
    let body = &rest[rest.find('[').unwrap() + 1..];
    body[..body.find(']').unwrap()]
        .split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

#[test]
fn shard_ids_equal_plan() {
    let s =
        std::fs::read_to_string(shard_path("shards/world-biome-catalog-later/shard.json")).unwrap();
    let p = std::fs::read_to_string(shard_path("shard-plan.json")).unwrap();
    assert_eq!(ids(&s), plan(&p, "world-biome-catalog-later"));
    assert_eq!(ids(&s).len(), 16);
    assert!(
        std::path::Path::new(&shard_path("shards/world-biome-catalog-later/README.md")).is_file()
    );
}

#[test]
fn sickle_cuts_three_by_three_plants_and_reeds_only() {
    let area = sickle_area([10, 5, -3]);
    assert_eq!(area.len(), 9);
    assert!(area.contains(&[9, 5, -4]) && area.contains(&[11, 5, -2]));
    use Cuttable::*;
    let kinds = [
        PlantSpecialty,
        Reed,
        CrystalCluster,
        Other,
        Reed,
        Other,
        Other,
        PlantSpecialty,
        CrystalCluster,
    ];
    assert_eq!(sickle_cut(&kinds), vec![0, 1, 4, 7]);
    assert_eq!(sickle_wear(0), Some(4));
    assert_eq!(sickle_wear(2), Some(1));
    assert_eq!(sickle_wear(3), None);
}

#[test]
fn compass_points_to_nearest_or_falls_back_to_guarantee() {
    let c = [[30, 0], [-5, 4], [0, -50]];
    assert_eq!(compass_target([0, 0], &c), Some([-5, 4]));
    assert_eq!(compass_target([0, 0], &[]), None);
    assert_eq!(compass_point([0, 0], &[], Some([1, 0])), Some([1, 0]));
    assert_eq!(compass_point([0, 0], &c, Some([1, 0])), Some([-5, 4]));
    // 距离相同取坐标较小者，结果与输入顺序无关。
    assert_eq!(compass_target([0, 0], &[[3, 4], [-3, 4]]), Some([-3, 4]));
    assert_eq!(compass_target([0, 0], &[[-3, 4], [3, 4]]), Some([-3, 4]));
}

#[test]
fn guide_lists_all_biomes_and_hides_undiscovered_specialties() {
    let all = [Biome::Meadow, Biome::Tundra];
    let rows = guide(
        &all,
        &|b| b == Biome::Meadow,
        &|_| vec!["base:x".to_owned()],
    );
    assert_eq!(rows.len(), 2);
    assert!(rows[0].discovered && rows[0].specialties.is_some());
    assert!(!rows[1].discovered && rows[1].specialties.is_none());
    assert!(!rows[1].climate.is_empty());
}

#[test]
fn hardpan_only_under_dry_and_red_sand() {
    assert!(has_hardpan(Biome::Scrub) && has_hardpan(Biome::RedSand));
    assert!(!has_hardpan(Biome::Meadow));
    assert_eq!(HARDPAN_DROP, "base:dirt");
}

#[test]
fn saplings_and_flora_map_to_logs_and_biomes() {
    assert_eq!(sapling_log("base:sapling_oak"), Some("base:log"));
    assert_eq!(sapling_log("base:sapling_steam"), Some("base:log_steam"));
    assert_eq!(sapling_log("base:sapling_x"), None);
    assert_eq!(flora_biome("base:flora_dune"), Some(Biome::RedSand));
    assert_eq!(flora_biome("base:flora_x"), None);
}
