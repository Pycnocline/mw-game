//! 放置规则（#1669）与参考实现的比对。期望值全部来自 fixtures/worldgen/late-placement-v1.json，
//! 该文件由 tools/worldgen_oracle.py 独立推导，不取自本实现。

use mw_oredist::{builtin_tables, deposits_in_rect, RegionDeposits};
use mw_worldgen::{
    hash::{below, hash3},
    ores::DepositSource,
    palette::BlockId,
    stages::OreStage,
    terrain::HeightSource,
    ChunkAccess, Palette, Stage, WorldGen,
};
use serde_json::Value;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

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

/// 给每个方块名分配一个互不相同的编号，便于反查。
#[derive(Default)]
struct Names(RefCell<Vec<String>>);
impl Names {
    fn id(&self, n: &str) -> Option<BlockId> {
        let mut v = self.0.borrow_mut();
        let i = v.iter().position(|x| x == n).unwrap_or_else(|| {
            v.push(n.to_owned());
            v.len() - 1
        });
        Some(BlockId(1000 + i as u32))
    }
    fn name(&self, id: BlockId) -> Option<String> {
        let i = id.0.checked_sub(1000)? as usize;
        self.0.borrow().get(i).cloned()
    }
}

#[test]
fn outcrop_columns_and_blocks_match_the_reference() {
    let tables = builtin_tables().unwrap();
    let names = Names::default();
    let mut seen = BTreeSet::new();
    for c in fixture()["deposits"].as_array().unwrap() {
        let region = c["region"].as_str().unwrap();
        let t = tables.iter().find(|t| t.region == region).unwrap();
        let src = RegionDeposits::from_table(t, &|n| names.id(n), 96, 16, 65).unwrap();
        let r: Vec<i64> = c["rect"].as_array().unwrap().iter().map(int).collect();
        let height = Model("terrace");
        let got = src.anchors_in(int(&c["seed"]), &height, r[0], r[1], r[2], r[3]);
        for (g, w) in got.iter().zip(c["anchors"].as_array().unwrap()) {
            let out = src.kinds()[g.kind].outcrop.unwrap();
            assert_eq!(
                names.name(out.block).unwrap(),
                w["outcrop"].as_str().unwrap()
            );
            assert_eq!(out.count as i64, int(&w["count"]));
            let cols = g.columns(int(&c["seed"]), &height, src.kinds());
            let want: Vec<(i64, i64)> = w["columns"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| (int(&p[0]), int(&p[1])))
                .collect();
            assert_eq!(cols, want, "{region} {g:?}");
            seen.insert(w["outcrop"].as_str().unwrap().to_owned());
        }
    }
    for n in [
        "outcrop_titanium",
        "outcrop_tungsten",
        "outcrop_iridium",
        "outcrop_generic",
        "outcrop_iron",
    ] {
        assert!(seen.contains(n), "{n}");
    }
}

#[test]
fn generated_chunks_carry_exactly_the_reference_outcrops() {
    let tables = builtin_tables().unwrap();
    let names = Names::default();
    let case = |region: &str, seed: i64| {
        fixture()["deposits"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["region"] == region && int(&c["seed"]) == seed && c["rect"][0] == -200)
            .cloned()
            .unwrap()
    };
    for region in ["near", "home"] {
        let c = case(region, 42);
        let t = tables.iter().find(|t| t.region == region).unwrap();
        let src = RegionDeposits::from_table(t, &|n| names.id(n), 96, 16, 65).unwrap();
        let mut g = WorldGen::standard(42, Palette::register(&mut Default::default()).unwrap());
        g.height = Box::new(Model("terrace"));
        g.deposits = Box::new(src);
        g.stages = vec![Box::new(OreStage)];
        // 只比对远离矩形边缘的区域，边缘外锚点的露头列最多伸进 3 格。
        let inside = |x: i64, z: i64| x.abs() <= 196 && z.abs() <= 196;
        let mut want = BTreeSet::new();
        for w in c["anchors"].as_array().unwrap() {
            for p in w["columns"].as_array().unwrap() {
                let (x, z) = (int(&p[0]), int(&p[1]));
                if inside(x, z) {
                    want.insert((x, z, w["outcrop"].as_str().unwrap().to_owned()));
                }
            }
        }
        let mut got = BTreeSet::new();
        let ctx = g.ctx();
        for cz in -13..=12 {
            for cx in -13..=12 {
                for cy in 3..=4 {
                    let mut chunk = Writes {
                        origin: [cx * 16, cy * 16, cz * 16],
                        writes: BTreeMap::new(),
                    };
                    OreStage.apply(&ctx, &mut chunk);
                    for ([x, _, z], b) in chunk.writes {
                        let n = names.name(b).filter(|n| n.starts_with("outcrop_"));
                        if let (Some(n), true) = (n, inside(x, z)) {
                            got.insert((x, z, n));
                        }
                    }
                }
            }
        }
        assert!(want.len() > 20, "{region} {}", want.len());
        assert_eq!(got, want, "{region}");
    }
}

/// 记录阶段写入的位置；区块内未写的格读作编号 0。
struct Writes {
    origin: [i64; 3],
    writes: BTreeMap<[i64; 3], BlockId>,
}
impl ChunkAccess for Writes {
    fn origin(&self) -> (i64, i64, i64) {
        let [x, y, z] = self.origin;
        (x, y, z)
    }
    fn get(&self, x: i64, y: i64, z: i64) -> Option<BlockId> {
        let p = [x, y, z];
        (0..3)
            .all(|i| (self.origin[i]..self.origin[i] + 16).contains(&p[i]))
            .then(|| *self.writes.get(&p).unwrap_or(&BlockId(0)))
    }
    fn set(&mut self, x: i64, y: i64, z: i64, id: BlockId) -> bool {
        let inside = self.get(x, y, z).is_some();
        if inside {
            self.writes.insert([x, y, z], id);
        }
        inside
    }
}

#[test]
fn deposit_info_matches_the_reference() {
    let tables = builtin_tables().unwrap();
    let mut n = 0;
    for c in fixture()["deposits"].as_array().unwrap() {
        let Some(want) = c["info"].as_array() else {
            continue;
        };
        let t = tables.iter().find(|t| t.region == c["region"]).unwrap();
        let r: Vec<i64> = c["rect"].as_array().unwrap().iter().map(int).collect();
        let got = deposits_in_rect(
            t,
            int(&c["seed"]),
            &Model("terrace"),
            [r[0], r[1], r[2], r[3]],
        )
        .unwrap();
        assert_eq!(got.len(), want.len());
        for (g, w) in got.iter().zip(want) {
            let at = |v: &Value| [int(&v[0]), int(&v[1]), int(&v[2])];
            assert_eq!(g.center, at(&w["center"]));
            assert_eq!(g.root, at(&w["root"]));
            assert_eq!(g.main, w["main"].as_str().unwrap());
            assert_eq!(g.band, w["band"].as_str().unwrap());
            assert_eq!(g.remaining as i64, int(&w["remaining"]));
            let comp: Vec<(String, i64)> = w["comp"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| (p[0].as_str().unwrap().to_owned(), int(&p[1])))
                .collect();
            let got: Vec<_> = g
                .comp
                .iter()
                .map(|(n, w)| (n.clone(), i64::from(*w)))
                .collect();
            assert_eq!(got, comp);
            n += 1;
        }
    }
    assert!(n > 30, "{n}");
}

#[test]
fn queries_ignore_how_the_rectangle_is_split() {
    let t = &builtin_tables().unwrap()[1];
    let h = Model("terrace");
    let all = deposits_in_rect(t, 3, &h, [-600, -600, 600, 600]).unwrap();
    let mut parts = deposits_in_rect(t, 3, &h, [-600, -600, 37, 600]).unwrap();
    parts.extend(deposits_in_rect(t, 3, &h, [38, -600, 600, 600]).unwrap());
    let key = |d: &mw_oredist::world_ore::DepositInfo| {
        (d.center[2].div_euclid(96), d.center[0].div_euclid(96))
    };
    parts.sort_by_key(key);
    let mut want = all.clone();
    want.sort_by_key(key);
    assert_eq!(parts, want);
    assert!(all.len() > 30);
}
