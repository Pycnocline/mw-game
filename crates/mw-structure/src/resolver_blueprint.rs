//! 天体解析炉蓝图（暂定布局，待设计）：控制器、外壳、三类环、四个口与能量口。
//!
//! 设计稿（`docs/design/endgame/singularity-reactor.md`）与分片 `endgame-cls-structure-1`
//! 只给出组成，没有给格子位置。下面是暂定的最小结构，控制器 `base:resolver_controller_tN` 在原点。
//! 每个结构等级 N（3 到 7）一张蓝图，外壳必须是同级的 `base:resolver_shell_tN`：
//!
//! - 外壳：`[±1,0,±1]` 四个角与正上方 `[0,1,0]`，必须有；
//! - 压缩环 `[0,0,1]` 必须有；时滞环 `[0,0,-1]`、稳定环 `[0,2,0]` 可空（不装即 0 级）；
//! - 样本入口 `[-1,0,0]`、产物出口 `[1,0,0]`、工质入口 `[0,-1,1]`、高温工质出口 `[0,-1,-1]`；
//! - 能量口：正下方 `[0,-1,0]` 必须有一个，`[±1,-1,0]` 可空（要么空气要么能量口），放口就多一路供电，功率均分。
//!   电缆从能量口正下方接进来。
//!
//! 环形骨架、分拣口、状态面板等分片里的其余方块暂不参与成形。

use mw_world::BlockRegistry;

/// 蓝图编号前缀，后接结构等级。
pub const RESOLVER_ID_PREFIX: &str = "base:resolver_t";
/// 结构等级范围，与规则库 `RESOLVER_TIERS` 一致。
pub const RESOLVER_LEVELS: std::ops::RangeInclusive<u8> = 3..=7;
/// 样本入口方块。
pub const RESOLVER_SAMPLE_PORT: &str = "base:resolver_sample_port";
/// 产物出口方块。
pub const RESOLVER_OUTPUT_PORT: &str = "base:resolver_output_port";
/// 工质入口方块。
pub const RESOLVER_MEDIUM_IN: &str = "base:resolver_medium_in";
/// 高温工质出口方块。
pub const RESOLVER_MEDIUM_OUT: &str = "base:resolver_medium_out";

/// 第 n 级控制器方块名。
pub fn resolver_controller_name(n: u8) -> String {
    format!("base:resolver_controller_t{n}")
}

/// 第 n 级能量口方块名。
pub fn resolver_port_name(n: u8) -> String {
    format!("base:resolver_energy_port_t{n}")
}

fn rings(kind: &str) -> Vec<String> {
    (1..=3)
        .map(|n| format!("base:resolver_{kind}_ring_t{n}"))
        .collect()
}

/// 蓝图用到的全部方块名。
pub fn resolver_block_names() -> Vec<String> {
    let mut out: Vec<String> = [
        RESOLVER_SAMPLE_PORT,
        RESOLVER_OUTPUT_PORT,
        RESOLVER_MEDIUM_IN,
        RESOLVER_MEDIUM_OUT,
    ]
    .map(str::to_owned)
    .to_vec();
    for n in RESOLVER_LEVELS {
        out.push(resolver_controller_name(n));
        out.push(format!("base:resolver_shell_t{n}"));
        out.push(resolver_port_name(n));
    }
    for k in ["compress", "lag", "stab"] {
        out.extend(rings(k));
    }
    out
}

fn cell(at: [i32; 3], blocks: &[String], port: Option<&str>, optional: bool) -> String {
    let [x, y, z] = at;
    let names: Vec<String> = blocks.iter().map(|n| format!("\"{n}\"")).collect();
    let port = port.map_or(String::new(), |p| format!(r#","port":"{p}""#));
    format!(
        r#"{{"at":[{x},{y},{z}],"blocks":[{}]{port},"optional":{optional}}}"#,
        names.join(",")
    )
}

/// 第 `level` 级解析炉的蓝图 JSON。
pub fn resolver_blueprint_json(level: u8) -> String {
    let shell = [format!("base:resolver_shell_t{level}")];
    let ports: Vec<String> = RESOLVER_LEVELS.map(resolver_port_name).collect();
    let mut cells = Vec::new();
    for at in [[1, 0, 1], [1, 0, -1], [-1, 0, 1], [-1, 0, -1], [0, 1, 0]] {
        cells.push(cell(at, &shell, None, false));
    }
    cells.push(cell([0, 0, 1], &rings("compress"), None, false));
    cells.push(cell([0, 0, -1], &rings("lag"), None, true));
    cells.push(cell([0, 2, 0], &rings("stab"), None, true));
    for (at, name, kind) in [
        ([-1, 0, 0], RESOLVER_SAMPLE_PORT, "item_in"),
        ([1, 0, 0], RESOLVER_OUTPUT_PORT, "item_out"),
        ([0, -1, 1], RESOLVER_MEDIUM_IN, "fluid_in"),
        ([0, -1, -1], RESOLVER_MEDIUM_OUT, "fluid_out"),
    ] {
        cells.push(cell(at, &[name.to_owned()], Some(kind), false));
    }
    cells.push(cell([0, -1, 0], &ports, Some("power"), false));
    for at in [[1, -1, 0], [-1, -1, 0]] {
        cells.push(cell(at, &ports, Some("power"), true));
    }
    format!(
        r#"{{"id":"{RESOLVER_ID_PREFIX}{level}","controllers":["{}"],"cells":[{}]}}"#,
        resolver_controller_name(level),
        cells.join(",")
    )
}

/// 各级蓝图；方块表缺任一方块时一张也不给，旧宿主照常运行。
pub fn resolver_blueprints(blocks: &dyn BlockRegistry) -> Vec<String> {
    if resolver_block_names()
        .iter()
        .all(|n| blocks.lookup(n).is_some())
    {
        RESOLVER_LEVELS.map(resolver_blueprint_json).collect()
    } else {
        Vec::new()
    }
}
