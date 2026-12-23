//! 菜肴分组验收共用的部分，以宏展开到各测试里。
#![allow(unused_macros)]

/// 后期菜肴三组共用的行解析与验收；各文件给出 `TABLE`、`GROUP`、`shard` 等。
macro_rules! cls_dish_tests {
    () => {
        const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");

        const MACHINES: [(&str, &str); 8] = [
            ("切", "base:cookware_board"),
            ("煮", "base:cookware_clay_pot"),
            ("煎", "base:cookware_pan"),
            ("烤", "base:cookware_earth_oven"),
            ("榨", "base:cookware_juicer"),
            ("发酵", "base:cookware_ferment_jar"),
            ("蒸", "base:cookware_steamer"),
            ("冻", "base:cookware_icebox"),
        ];

        struct Row {
            id: String,
            name: String,
            craft: String,
            procs: Vec<String>,
            parts: Vec<(String, u8)>,
            satiety: u32,
            groups: Vec<Category>,
            water: bool,
            optional: Vec<(String, u8)>,
        }

        fn list(s: &str) -> Vec<String> {
            if s == "-" {
                return Vec::new();
            }
            s.split(',').map(str::to_owned).collect()
        }

        fn counted(s: &str) -> Vec<(String, u8)> {
            list(s)
                .iter()
                .map(|p| {
                    let (id, n) = p.split_once('*').unwrap();
                    (format!("base:{id}"), n.parse().unwrap())
                })
                .collect()
        }

        fn rows() -> Vec<Row> {
            TABLE
                .lines()
                .map(|l| {
                    let f: Vec<&str> = l.split('|').collect();
                    Row {
                        id: f[0].into(),
                        name: f[1].into(),
                        craft: f[2].into(),
                        procs: list(f[3]),
                        parts: counted(f[4]),
                        satiety: f[5].parse().unwrap(),
                        groups: list(f[6])
                            .iter()
                            .map(|g| match g.as_str() {
                                "谷物" => Category::Grain,
                                "蔬果" => Category::Produce,
                                "肉蛋" => Category::MeatEgg,
                                "植物蛋白" => Category::PlantProtein,
                                _ => Category::Dairy,
                            })
                            .collect(),
                        water: f[7] == "1",
                        optional: counted(f[8]),
                    }
                })
                .collect()
        }

        fn shard() -> Value {
            let p = format!("{ROOT}/shards/{GROUP}/shard.json");
            serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
        }

        fn entry(s: &Value, id: &str) -> Value {
            let all = s["entries"].as_array().unwrap();
            all.iter().find(|e| e["id"] == id).unwrap().clone()
        }

        #[test]
        fn shard_rows_match_the_listed_recipes() {
            let s = shard();
            for row in rows() {
                let e = entry(&s, &row.id);
                assert_eq!(e["kind"], "item");
                assert_eq!(e["tier"], 0);
                assert_eq!(e["provisional"], false);
                assert_eq!(e["fields"]["craft"], row.craft.as_str());
                assert_eq!(e["fields"]["satiety"], row.satiety);
                assert_eq!(e["fields"]["processes"], json!(row.procs));
                let rec = &e["fields"]["recipes"][0];
                let pairs = |v: &[(String, u8)]| {
                    json!(v.iter().map(|p| json!([p.0, p.1])).collect::<Vec<_>>())
                };
                assert_eq!(rec["inputs"], pairs(&row.parts), "{}", row.id);
                assert_eq!(rec["outputs"], json!([[row.id, 1]]));
                if row.optional.is_empty() {
                    assert!(rec.get("optional_inputs").is_none(), "{}", row.id);
                } else {
                    assert_eq!(rec["optional_inputs"], pairs(&row.optional), "{}", row.id);
                }
                assert_eq!(
                    rec["needs_water"].as_bool().unwrap_or(false),
                    row.water,
                    "{}",
                    row.id
                );
                let machines: Vec<&str> = row
                    .procs
                    .iter()
                    .map(|p| MACHINES.iter().find(|m| m.0 == p).unwrap().1)
                    .collect();
                assert_eq!(rec["machines"], json!(machines));
                assert_eq!(machines_needed(recipe(&row.id).unwrap()), machines);
            }
        }

        #[test]
        fn cookware_decides_whether_a_dish_can_be_made() {
            let r = recipe(RECIPES[0].id).unwrap();
            assert_eq!(missing_for(r, &machines_needed(r)), Vec::<String>::new());
            assert_eq!(missing_for(r, &[]).len(), r.processes.len());
            // 电灶只提供煮、煎、烤，不提供切、榨、发酵、蒸、冻。
            let stove = ["base:stove_electric_t1"];
            for row in rows() {
                let r = recipe(&row.id).unwrap();
                let want: Vec<String> = row
                    .procs
                    .iter()
                    .filter(|p| !["煮", "煎", "烤"].contains(&p.as_str()))
                    .cloned()
                    .collect();
                assert_eq!(missing_for(r, &stove), want, "{}", row.id);
            }
        }

        #[test]
        fn unknown_recipes_and_foreign_extras_are_rejected() {
            assert!(matches!(
                cook("base:dish_missing"),
                Err(CookError::UnknownRecipe(_))
            ));
            let id = RECIPES[0].id;
            assert_eq!(
                cook_with(id, &["base:egg_x"]),
                Err(CookError::NotOptional("base:egg_x".into()))
            );
            let r = recipe(id).unwrap();
            let t = template(r).unwrap();
            let x = ingredient(r.parts[0].0).unwrap();
            let short: Vec<Vec<&_>> = vec![vec![&x; 5]];
            assert!(mw_diet::compose(&t, &short).is_err());
        }
    };
}

/// 园艺与菜肴 2 至 4 组共用的行解析与验收；各文件给出 `TABLE`、`shard` 等。
macro_rules! garden_dish_tests {
    () => {
        const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");

        const MACHINES: [(&str, &str); 6] = [
            ("切", "base:cookware_board"),
            ("煮", "base:cookware_clay_pot"),
            ("煎", "base:cookware_pan"),
            ("烤", "base:cookware_earth_oven"),
            ("榨", "base:cookware_juicer"),
            ("发酵", "base:cookware_ferment_jar"),
        ];

        struct Row {
            id: String,
            name: String,
            craft: String,
            procs: Vec<String>,
            parts: Vec<(String, u8)>,
            satiety: u32,
            groups: Vec<Category>,
        }

        fn rows() -> Vec<Row> {
            TABLE
                .lines()
                .map(|l| {
                    let f: Vec<&str> = l.split('|').collect();
                    let list =
                        |s: &str| -> Vec<String> { s.split(',').map(str::to_owned).collect() };
                    Row {
                        id: f[0].into(),
                        name: f[1].into(),
                        craft: f[2].into(),
                        procs: list(f[3]),
                        parts: list(f[4])
                            .iter()
                            .map(|p| {
                                let (id, n) = p.split_once('*').unwrap();
                                (format!("base:{id}"), n.parse().unwrap())
                            })
                            .collect(),
                        satiety: f[5].parse().unwrap(),
                        groups: list(f[6])
                            .iter()
                            .map(|g| match g.as_str() {
                                "谷物" => Category::Grain,
                                "蔬果" => Category::Produce,
                                "肉蛋" => Category::MeatEgg,
                                _ => Category::Dairy,
                            })
                            .collect(),
                    }
                })
                .collect()
        }

        fn entry(s: &Value, id: &str) -> Value {
            s["entries"]
                .as_array()
                .unwrap()
                .iter()
                .find(|e| e["id"] == id)
                .unwrap()
                .clone()
        }

        #[test]
        fn shard_rows_match_the_listed_recipes() {
            let s = shard();
            for row in rows() {
                let e = entry(&s, &row.id);
                assert_eq!(e["kind"], "item");
                assert_eq!(e["tier"], 0);
                assert_eq!(e["provisional"], false);
                assert_eq!(e["fields"]["craft"], row.craft.as_str());
                assert_eq!(e["fields"]["satiety"], row.satiety);
                assert_eq!(e["fields"]["processes"], serde_json::json!(row.procs));
                let rec = &e["fields"]["recipes"][0];
                let inputs: Vec<(String, u64)> = rec["inputs"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|i| (i[0].as_str().unwrap().to_owned(), i[1].as_u64().unwrap()))
                    .collect();
                let want: Vec<(String, u64)> = row
                    .parts
                    .iter()
                    .map(|p| (p.0.clone(), p.1.into()))
                    .collect();
                assert_eq!(inputs, want, "{}", row.id);
                assert_eq!(rec["outputs"][0][0], row.id.as_str());
                let machines: Vec<&str> = row
                    .procs
                    .iter()
                    .map(|p| MACHINES.iter().find(|m| m.0 == p).unwrap().1)
                    .collect();
                assert_eq!(rec["machines"], serde_json::json!(machines));
                assert_eq!(machines_needed(recipe(&row.id).unwrap()), machines);
            }
        }
    };
}
