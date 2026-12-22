//! 并行熔炉蓝图（暂定的普通版外形，巨构版另做）：3×3×3 的机壳方体，控制器在底层的一个角上。
//!
//! 三档控制器共用同一外形，档位只决定一批能吞多少。控制器露在外面三个面（两个侧面和底面），正好接电缆、进料口和出料口。

/// 三档控制器方块名。
pub const BULK_FURNACES: [&str; 3] = [
    "base:bulk_furnace_t1",
    "base:bulk_furnace_t2",
    "base:bulk_furnace_t3",
];
/// 机壳方块名。
pub const BULK_FURNACE_CASING: &str = "base:bulk_furnace_casing";

/// 机壳相对控制器的位置（朝北基准），共 26 格。
pub fn bulk_furnace_casings() -> Vec<[i32; 3]> {
    let mut out = Vec::with_capacity(26);
    for x in 0..=2 {
        for y in 0..=2 {
            for z in 0..=2 {
                if [x, y, z] != [0, 0, 0] {
                    out.push([x, y, z]);
                }
            }
        }
    }
    out
}

/// 蓝图 JSON。
pub fn bulk_furnace_blueprint_json() -> String {
    let controllers: Vec<String> = BULK_FURNACES.iter().map(|k| format!("\"{k}\"")).collect();
    let controllers = controllers.join(",");
    let mut cells = vec![format!(r#"{{"at":[0,0,0],"blocks":[{controllers}]}}"#)];
    for [x, y, z] in bulk_furnace_casings() {
        cells.push(format!(
            r#"{{"at":[{x},{y},{z}],"blocks":["{BULK_FURNACE_CASING}"]}}"#
        ));
    }
    format!(
        r#"{{"id":"base:bulk_furnace","controllers":[{controllers}],"cells":[{}]}}"#,
        cells.join(",")
    )
}
