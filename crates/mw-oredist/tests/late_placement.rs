//! 放置规则（#1669）与参考实现的比对。期望值全部来自 fixtures/worldgen/late-placement-v1.json，
//! 该文件由 tools/worldgen_oracle.py 独立推导，不取自本实现。

use mw_oredist::{builtin_tables, RegionDeposits};
use mw_worldgen::{
    hash::{below, hash3},
    ores::DepositSource,
    palette::BlockId,
    terrain::HeightSource,
};
use serde_json::Value;

fn fixture() -> Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/worldgen/late-placement-v1.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// 固定的整数高度模型，公式与参考实现一致。
struct Model(&'static str);
impl HeightSource for Model {
    fn surface(&self, _seed: i64, x: i64, z: i64) -> i64 {
        match self.0 {
            "flat70" => 70,
            "terrace" => 58 + (x.div_euclid(5) * 3 + z.div_euclid(7) * 5).rem_euclid(17),
            "gentle" => 64 + (x + z).div_euclid(24).rem_euclid(4),
            other => panic!("未知高度模型 {other}"),
        }
    }
}

fn int(v: &Value) -> i64 {
    v.as_i64().unwrap()
}

#[test]
fn hash_matches_the_reference() {
    for c in fixture()["hash"].as_array().unwrap() {
        let h = hash3(
            int(&c["seed"]),
            c["purpose"].as_u64().unwrap() as u32,
            int(&c["x"]),
            int(&c["y"]),
            int(&c["z"]),
        );
        assert_eq!(format!("{h:016x}"), c["hash"].as_str().unwrap(), "{c}");
        assert_eq!(below(h, 7), c["below7"].as_u64().unwrap());
        assert_eq!(below(h, 10000), c["below10000"].as_u64().unwrap());
    }
}

#[test]
fn region_anchors_match_the_reference() {
    let tables = builtin_tables().unwrap();
    // 方块编号与锚点无关，任意给定即可。
    let resolve = |n: &str| Some(BlockId(n.len() as u32 + 1));
    let mut checked = 0;
    for c in fixture()["deposits"].as_array().unwrap() {
        let region = c["region"].as_str().unwrap();
        let t = tables.iter().find(|t| t.region == region).unwrap();
        let src = RegionDeposits::from_table(t, &resolve, 96, 16, 65).unwrap();
        let r: Vec<i64> = c["rect"].as_array().unwrap().iter().map(int).collect();
        let height = Model(match c["height"].as_str().unwrap() {
            "terrace" => "terrace",
            other => panic!("{other}"),
        });
        let got = src.anchors_in(int(&c["seed"]), &height, r[0], r[1], r[2], r[3]);
        let want = c["anchors"].as_array().unwrap();
        assert_eq!(got.len(), want.len(), "{region} {r:?}");
        for (g, w) in got.iter().zip(want) {
            assert_eq!(
                (g.x, g.y, g.z, g.kind as i64),
                (int(&w["x"]), int(&w["y"]), int(&w["z"]), int(&w["kind"])),
                "{region}"
            );
            checked += 1;
        }
    }
    assert!(checked > 150, "{checked}");
}
