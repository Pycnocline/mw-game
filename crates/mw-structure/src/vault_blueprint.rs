//! 分层储能塔蓝图（暂定布局，待设计）：核心、储能层、稳定器、能量口与外壳。
//!
//! 设计稿（`docs/design/endgame/energy-vault.md`）与分片 `endgame-cls-structure-2` 只给出组成，
//! 没有给格子位置。这里的布局是暂定的最小结构，核心 `base:vault_core` 在原点：
//!
//! - 储能层沿 +y 一格一层：`[0,n,0]` 放 `base:vault_layer_tn`，n 从 1 到 8。第 1 层必须有，
//!   第 2 至 8 层可空；层数由接线按“从第 1 层起连续”数。层竖直排列，所以四个水平朝向读出同一个层数；
//! - 稳定器 `base:vault_stabilizer` 在核心东西南北紧邻的四格（与规则库 `STABILIZER_OFFSETS` 一致）。
//!   这四格在蓝图里是可空格：缺了稳定器塔仍然成形，由接线按“缺失即停止输入输出、存量保留”处理并报告坐标；
//! - 外壳 `base:vault_shell` 在核心所在层的四个角 `[±1,0,±1]`，必须有；
//! - 能量口 `base:vault_port_t3` 至 `t7`：核心正下方 `[0,-1,0]` 必须有一个，下层十字的另外四格
//!   `[±1,-1,0]`、`[0,-1,±1]` 可空，放口就多一个口。
//!
//! 蓝图只回答“成没成形、口在哪”，成形后塔做什么由接线模块 `mw-mod-endgame-site` 负责。

use mw_world::BlockRegistry;

/// 蓝图编号。
pub const VAULT_ID: &str = "base:vault_tower";
/// 核心方块（控制器）。
pub const VAULT_CORE: &str = "base:vault_core";
/// 稳定器方块。
pub const VAULT_STABILIZER: &str = "base:vault_stabilizer";
/// 外壳方块。
pub const VAULT_SHELL: &str = "base:vault_shell";
/// 储能层最多层数，与规则库 `vault_tower::MAX_LAYERS` 一致。
pub const VAULT_MAX_LAYERS: u8 = 8;
/// 能量口的供电等级范围，与规则库 `PORT_TIERS` 一致。
pub const VAULT_PORT_TIERS: std::ops::RangeInclusive<u8> = 3..=7;

/// 第 n 层储能层的方块名。
pub fn vault_layer_name(n: u8) -> String {
    format!("base:vault_layer_t{n}")
}

/// 第 n 级能量口的方块名。
pub fn vault_port_name(tier: u8) -> String {
    format!("base:vault_port_t{tier}")
}

/// 蓝图用到的全部方块名，含核心。
pub fn vault_block_names() -> Vec<String> {
    let mut out = vec![
        VAULT_CORE.to_owned(),
        VAULT_STABILIZER.to_owned(),
        VAULT_SHELL.to_owned(),
    ];
    out.extend((1..=VAULT_MAX_LAYERS).map(vault_layer_name));
    out.extend(VAULT_PORT_TIERS.map(vault_port_name));
    out
}

fn list(names: &[String]) -> String {
    names
        .iter()
        .map(|n| format!("\"{n}\""))
        .collect::<Vec<_>>()
        .join(",")
}

fn cell(at: [i32; 3], blocks: &[String], port: bool, optional: bool) -> String {
    let [x, y, z] = at;
    let port = if port { r#","port":"power""# } else { "" };
    format!(
        r#"{{"at":[{x},{y},{z}],"blocks":[{}]{port},"optional":{optional}}}"#,
        list(blocks)
    )
}

/// 储能塔蓝图 JSON，方块名按 `Blueprint::from_json` 解析。
pub fn vault_blueprint_json() -> String {
    let shell = [VAULT_SHELL.to_owned()];
    let stab = [VAULT_STABILIZER.to_owned()];
    let ports: Vec<String> = VAULT_PORT_TIERS.map(vault_port_name).collect();
    let mut cells = Vec::new();
    for at in [[1, 0, 1], [1, 0, -1], [-1, 0, 1], [-1, 0, -1]] {
        cells.push(cell(at, &shell, false, false));
    }
    for at in [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]] {
        cells.push(cell(at, &stab, false, true));
    }
    for n in 1..=VAULT_MAX_LAYERS {
        let layer = [vault_layer_name(n)];
        cells.push(cell([0, n as i32, 0], &layer, false, n > 1));
    }
    cells.push(cell([0, -1, 0], &ports, true, false));
    for at in [[1, -1, 0], [-1, -1, 0], [0, -1, 1], [0, -1, -1]] {
        cells.push(cell(at, &ports, true, true));
    }
    format!(
        r#"{{"id":"{VAULT_ID}","controllers":["{VAULT_CORE}"],"cells":[{}]}}"#,
        cells.join(",")
    )
}

/// 蓝图 JSON，方块表缺少任一方块时不给，旧宿主照常运行。
pub fn vault_blueprint(blocks: &dyn BlockRegistry) -> Option<String> {
    vault_block_names()
        .iter()
        .all(|n| blocks.lookup(n).is_some())
        .then(vault_blueprint_json)
}
