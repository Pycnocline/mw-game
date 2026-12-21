//! 终局分区：分层储能塔（三层，布局暂定，见 `mw_structure::vault_blueprint`）。像玩家一样搭出核心、
//! 角壳、四个稳定器、三层储能层与口下的一格能量口，成形后第一个口登记成电网储能；
//! 往里存一笔能量，存档重读后存量必须原样保留。
//!
//! 期望值由设计独立推导：塔没有自损，也没有连电网，所以存量只会等于放进去的数。
//! 容量按层数（三层 16,000,000,000 单位）与缺稳定器停止输入输出，在 `mw-factory-host` 的集成测试里手算。

use crate::ctx::{goto, put, settle};
use crate::plants::{block, off};
use crate::ZoneReport;
use mw_play::VoxelGame;
use mw_world::BlockPos;

const CORE: BlockPos = BlockPos {
    x: 300,
    y: 66,
    z: 3000,
};
/// 放进塔里的存量，单位。
const STORED_UNITS: u64 = 123_456;
const PORT: [i32; 3] = [0, -1, 0];

fn stored(game: &mut VoxelGame) -> Option<u64> {
    let ind = game.industry()?;
    let f = &ind.shop.factory;
    let i = f.power.site_store(off(CORE, PORT))?;
    Some(f.plant.grid().stored(i) / 1000)
}

fn line(got: Option<u64>, prefix: &str) -> String {
    match got {
        Some(n) if n == STORED_UNITS => format!("{prefix}ok 储能塔存量 {n} 单位"),
        _ => format!("{prefix}FAIL 储能塔存量应为 {STORED_UNITS}，实际 {got:?}"),
    }
}

/// 搭三层储能塔，往储能里存一笔能量。
pub fn build(game: &mut VoxelGame) -> Result<ZoneReport, String> {
    let mut report = ZoneReport {
        id: "endgame_tower".into(),
        center: [CORE.x, CORE.y, CORE.z],
        title: "分层储能塔（三层，容量 16,000,000,000，存量存档保留）".into(),
        lines: Vec::new(),
    };
    goto(game, CORE)?;
    let mut cells: Vec<([i32; 3], String)> = vec![([0, 0, 0], "vault_core".into())];
    for d in [[1, 0, 1], [1, 0, -1], [-1, 0, 1], [-1, 0, -1]] {
        cells.push((d, "vault_shell".into()));
    }
    for d in [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]] {
        cells.push((d, "vault_stabilizer".into()));
    }
    for n in 1..=3 {
        cells.push(([0, n, 0], format!("vault_layer_t{n}")));
    }
    cells.push((PORT, "vault_port_t5".into()));
    for (d, name) in &cells {
        let id = block(game, name)?;
        put(game, off(CORE, *d), id)?;
    }
    settle(game, 5);
    let Some(ind) = game.industry() else {
        return Err("工业未装配".into());
    };
    let f = &mut ind.shop.factory;
    let Some(i) = f.power.site_store(off(CORE, PORT)) else {
        report
            .lines
            .push("FAIL 储能塔没有成形：能量口没有登记成电网储能".into());
        return Ok(report);
    };
    f.plant.grid_mut().set_stored(i, STORED_UNITS * 1000);
    report.lines.push(line(stored(game), ""));
    Ok(report)
}

/// 读档后核对：存量原样保留。
pub fn verify(game: &mut VoxelGame) -> Result<Vec<String>, String> {
    goto(game, CORE)?;
    settle(game, 5);
    Ok(vec![line(stored(game), "读档后保留：")])
}
