//! 放置规则（#1669）与参考实现的比对。期望值全部来自 fixtures/worldgen/late-placement-v1.json，
//! 该文件由 tools/worldgen_oracle.py 独立推导，不取自本实现。

use mw_ruins::{
    anchor_in_cell, island_block_at, island_in_cell, plan_ruin, ruin_anchors_in, ruin_block_at,
    ArchiveKind, IslandBlock, RuinBlock, RuinConfig, SeededRolls, Theme,
};
use mw_worldgen::terrain::HeightSource;
use serde_json::Value;

fn fixture() -> Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/worldgen/late-placement-v1.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// 固定的整数高度模型，公式与参考实现一致。
struct Model(String);
impl HeightSource for Model {
    fn surface(&self, _seed: i64, x: i64, z: i64) -> i64 {
        match self.0.as_str() {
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

fn triple(v: &Value) -> [i64; 3] {
    let a = v.as_array().unwrap();
    [int(&a[0]), int(&a[1]), int(&a[2])]
}

#[test]
fn islands_match_the_reference() {
    let mut n = 0;
    for c in fixture()["islands"].as_array().unwrap() {
        let seed = int(&c["seed"]);
        let rolls = SeededRolls { seed };
        let cfg = Default::default();
        for w in c["islands"].as_array().unwrap() {
            let cell = w["cell"].as_array().unwrap();
            let p = island_in_cell(&cfg, &rolls, int(&cell[0]), int(&cell[1])).unwrap();
            assert_eq!(p.center, triple(&w["center"]));
            assert_eq!(p.radius, int(&w["radius"]));
            assert_eq!(p.thickness, int(&w["thickness"]));
            let theme = ["crystal", "slag", "tundra"][p.theme as usize];
            assert_eq!(theme, w["theme"].as_str().unwrap());
            assert!(matches!(
                p.theme,
                Theme::Crystal | Theme::Slag | Theme::Tundra
            ));
            assert_eq!(p.cluster, triple(&w["cluster"]));
            let want: Vec<[i64; 3]> = w["outcrops"]
                .as_array()
                .unwrap()
                .iter()
                .map(triple)
                .collect();
            assert_eq!(p.outcrops().map(|o| o.to_vec()).unwrap_or_default(), want);
            // 逐格扫描岛的包围盒：露头方块恰好出现在期望位置，其余格不是露头。
            let [cx, cy, cz] = p.center;
            let mut found = vec![];
            for x in cx - p.radius..=cx + p.radius {
                for z in cz - p.radius..=cz + p.radius {
                    for y in cy - 12..=cy + 2 {
                        if island_block_at(&p, &rolls, x, y, z) == Some(IslandBlock::Outcrop) {
                            found.push([x, y, z]);
                        }
                    }
                }
            }
            found.sort();
            let mut sorted = want.clone();
            sorted.sort();
            assert_eq!(found, sorted);
            let spec = w["specialty"].as_array().unwrap();
            for (g, e) in p.specialty.iter().zip(spec) {
                assert_eq!(*g, triple(e));
            }
            n += 1;
        }
    }
    assert!(n > 40);
}

#[test]
fn ruin_anchors_and_plans_match_the_reference() {
    let cfg = RuinConfig::default();
    let mut n = 0;
    for c in fixture()["ruins"].as_array().unwrap() {
        let (seed, height) = (int(&c["seed"]), Model(c["height"].as_str().unwrap().into()));
        let rolls = SeededRolls { seed };
        let r: Vec<i64> = c["rect"].as_array().unwrap().iter().map(int).collect();
        // 逐单元求锚点，与参考实现对矩形求得的列表逐个比对（先 z 后 x）。
        let mut got = vec![];
        for cz in (r[1] - 9).div_euclid(128)..=(r[3] + 9).div_euclid(128) {
            for cx in (r[0] - 9).div_euclid(128)..=(r[2] + 9).div_euclid(128) {
                if let Some(a) = anchor_in_cell(&cfg, &rolls, &height, seed, cx, cz) {
                    let near = |v: i64, lo: i64, hi: i64| (lo - 9..=hi + 9).contains(&v);
                    if near(a.x, r[0], r[2]) && near(a.z, r[1], r[3]) {
                        got.push((a, cx, cz));
                    }
                }
            }
        }
        let want = c["anchors"].as_array().unwrap();
        assert_eq!(got.len(), want.len());
        for ((a, cx, cz), w) in got.iter().zip(want) {
            assert_eq!(
                (a.x, a.z, a.surface),
                (int(&w["x"]), int(&w["z"]), int(&w["surface"]))
            );
            let plan = plan_ruin(*a, &rolls, *cx, *cz);
            assert_eq!(plan.id, w["id"].as_u64().unwrap());
            for (l, e) in plan.layers.iter().zip(w["layers"].as_array().unwrap()) {
                assert_eq!(i64::from(l.arrival), int(&e["arrival"]));
                assert_eq!(l.stair.map(i64::from), e["stair"].as_i64());
                let chests: Vec<i64> = l.chests.iter().map(|&c| i64::from(c)).collect();
                let want: Vec<i64> = e["chests"].as_array().unwrap().iter().map(int).collect();
                assert_eq!(chests, want);
            }
            n += 1;
        }
    }
    assert!(n > 100);
}

#[test]
fn ruin_anchor_query_matches_the_reference() {
    let cfg = RuinConfig::default();
    for c in fixture()["ruins"].as_array().unwrap() {
        let (seed, height) = (int(&c["seed"]), Model(c["height"].as_str().unwrap().into()));
        let r: Vec<i64> = c["rect"].as_array().unwrap().iter().map(int).collect();
        let got = ruin_anchors_in(&cfg, seed, &height, [r[0], r[1]], [r[2], r[3]]);
        let want = c["anchors"].as_array().unwrap();
        assert_eq!(got.len(), want.len());
        for (a, w) in got.iter().zip(want) {
            assert_eq!(
                (a.x, a.z, a.surface),
                (int(&w["x"]), int(&w["z"]), int(&w["surface"]))
            );
        }
    }
}

#[test]
fn archive_rooms_and_blocks_match_the_reference() {
    let cfg = RuinConfig::default();
    let mut ruins = 0;
    for c in fixture()["ruins"].as_array().unwrap() {
        let (seed, height) = (int(&c["seed"]), Model(c["height"].as_str().unwrap().into()));
        let rolls = SeededRolls { seed };
        for w in c["anchors"].as_array().unwrap() {
            let a = anchor_in_cell(
                &cfg,
                &rolls,
                &height,
                seed,
                int(&w["x"]).div_euclid(128),
                int(&w["z"]).div_euclid(128),
            )
            .unwrap();
            let plan = plan_ruin(a, &rolls, a.x.div_euclid(128), a.z.div_euclid(128));
            for (l, e) in plan.layers.iter().zip(w["layers"].as_array().unwrap()) {
                assert_eq!(l.archive.map(i64::from), e["archive_room"].as_i64());
                let name = match ArchiveKind::of_layer(l.k) {
                    Some(ArchiveKind::Near) => Some("ruin_archive"),
                    Some(ArchiveKind::Far) => Some("ruin_archive_far"),
                    Some(ArchiveKind::Deep) => Some("ruin_archive_deep"),
                    None => None,
                };
                assert_eq!(name, e["archive"].as_str());
            }
            // 逐格扫描整个足迹：每个遗迹恰好 3 个档案柜（第 1、3、4 层）和 8 个箱子，
            // 位置在房间中心、层内最低一格，且互不重合。
            let (mut chests, mut archives) = (0, vec![]);
            for x in a.x - 9..=a.x + 9 {
                for z in a.z - 9..=a.z + 9 {
                    for y in a.surface - 24..=a.surface + 3 {
                        match ruin_block_at(&plan, &rolls, x, y, z) {
                            Some(RuinBlock::Chest) => chests += 1,
                            Some(RuinBlock::Archive(k)) => archives.push((k, [x, y, z])),
                            _ => {}
                        }
                    }
                }
            }
            assert_eq!(chests, 8);
            let kinds: Vec<_> = archives.iter().map(|a| a.0).collect();
            assert_eq!(kinds.len(), 3);
            for k in [ArchiveKind::Near, ArchiveKind::Far, ArchiveKind::Deep] {
                assert!(kinds.contains(&k));
            }
            for (k, [x, y, z]) in archives {
                let layer = plan
                    .layers
                    .iter()
                    .position(|l| ArchiveKind::of_layer(l.k) == Some(k));
                let plate = layer.unwrap() as i64;
                // 层内最低一格：深度 = 4 + 5 * 层 + 4。
                assert_eq!(a.surface - y, 8 + 5 * plate);
                let room = plan.layers[plate as usize].archive.unwrap() as i64;
                assert_eq!(x - a.x + 9, room % 3 * 6 + 3);
                assert_eq!(z - a.z + 9, room / 3 * 6 + 3);
            }
            ruins += 1;
        }
    }
    assert!(ruins > 100);
}
