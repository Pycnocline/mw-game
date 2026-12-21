//! 档案柜标记与罗盘读数。期望值取自参考实现的固件，不取自本实现。

use mw_mod_worldext::{archive_marks, compass};
use mw_oredist::builtin_tables;
use mw_ruins::ArchiveKind;
use mw_worldgen::terrain::HeightSource;
use serde_json::Value;

fn fixture() -> Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/worldgen/late-placement-v1.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

struct Model(String);
impl HeightSource for Model {
    fn surface(&self, _: i64, x: i64, z: i64) -> i64 {
        match self.0.as_str() {
            "flat70" => 70,
            "terrace" => 58 + (x.div_euclid(5) * 3 + z.div_euclid(7) * 5).rem_euclid(17),
            other => panic!("未知高度模型 {other}"),
        }
    }
}

fn int(v: &Value) -> i64 {
    v.as_i64().unwrap()
}

#[test]
fn archive_marks_match_the_reference() {
    let tables = builtin_tables().unwrap();
    let home = tables.iter().find(|t| t.region == "home").unwrap();
    let kinds = [
        ("near", ArchiveKind::Near),
        ("far", ArchiveKind::Far),
        ("deep", ArchiveKind::Deep),
    ];
    for c in fixture()["archives"].as_array().unwrap() {
        let height = Model(c["height"].as_str().unwrap().into());
        let ruin = [int(&c["ruin"][0]), int(&c["ruin"][1])];
        for (name, kind) in kinds {
            let got: Vec<_> = archive_marks(home, int(&c["seed"]), &height, kind, ruin)
                .unwrap()
                .into_iter()
                .map(|m| serde_json::json!([m.pos[0], m.pos[1], m.pos[2], m.level, m.main]))
                .collect();
            assert!(!got.is_empty());
            assert_eq!(Value::from(got), c["marks"][name], "{name} {c}");
        }
    }
}

#[test]
fn compass_matches_the_reference() {
    let mut some = 0;
    for c in fixture()["compass"].as_array().unwrap() {
        let height = Model(c["height"].as_str().unwrap().into());
        let from = [int(&c["from"][0]), int(&c["from"][1])];
        let got = compass(int(&c["seed"]), &height, from).map(|b| b.0);
        assert_eq!(got.map(u64::from), c["bearing"].as_u64(), "{c}");
        some += usize::from(got.is_some());
    }
    assert!(some > 4);
}
