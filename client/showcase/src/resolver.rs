//! 天体解析炉分区：三级炉接五档电源，一份区域样本出一批三种产物。
//!
//! 期望值取自设计篇验收样例：一级压缩环、无时滞与稳定环时每批 600 秒、产出率 70%，
//! 轻金属粉 420、硅砂 210、痕量 10（10.5 的余量 500 千分之一进下一批，读档后第 2 批出 11）。
//! 展示世界里别的分区也在推进游戏时间，所以每次只放一批的样本与工质，产出数量因此是定值。

use crate::ctx::{advance_ms, goto, settle};
use crate::factory::{stock, Cell, PLACE_Y};
use crate::ZoneReport;
use mw_play::VoxelGame;
use mw_world::{BlockPos, BlockRegistry};

/// 控制器位置：能量口在下面一格，电缆与发电机在下面两格。
const CORE: BlockPos = BlockPos::new(250, PLACE_Y + 2, 3200);
const SAMPLE: [i32; 3] = [-1, 0, 0];
const OUTPUT: [i32; 3] = [1, 0, 0];
const GAS: [i32; 3] = [0, -1, 1];
const HOT: [i32; 3] = [0, -1, -1];
/// 一批 600 秒再加余量，毫秒。
const BATCH_MS: u64 = 620_000;

fn off(d: [i32; 3]) -> BlockPos {
    CORE.offset(d)
}

/// 发电机在电缆尽头；补燃料沿用工厂区的做法（发电机在“设备”西侧两格）。
fn refuel(game: &mut VoxelGame) {
    let cell = Cell {
        station: "particle_collector".into(),
        recipes: Vec::new(),
    };
    if let Some(ind) = game.industry() {
        stock(ind, &cell, off([4, -2, 0]));
    }
}

/// 放一份样本和一批工质，清空高温工质出口。返回是否全部放进去了。
fn supply(game: &mut VoxelGame) -> bool {
    let Some(ind) = game.industry() else {
        return false;
    };
    let (Some(sample), Some(gas)) = (
        ind.items().id("region_sample_t1"),
        ind.shop.fluid_id("resolver_medium_gas"),
    ) else {
        return false;
    };
    ind.with_machine(off(HOT), |m| {
        for t in &m.tanks_out {
            t.write().unwrap_or_else(|e| e.into_inner()).drain(u32::MAX);
        }
    });
    let put = ind.with_machine(off(SAMPLE), |m| m.input.insert(sample.0, 1));
    let filled = ind.with_machine(off(GAS), |m| {
        m.tanks_in.first().and_then(|t| {
            let mut t = t.write().unwrap_or_else(|e| e.into_inner());
            t.fill(gas, 100_000).ok()
        })
    });
    put == Some(1) && filled == Some(Some(100_000))
}

fn products(game: &mut VoxelGame) -> Option<[u32; 3]> {
    let ind = game.industry()?;
    let mut ids = [0; 3];
    for (slot, key) in ids
        .iter_mut()
        .zip(["powder_aluminum", "powder_quartz", "powder_platinum"])
    {
        *slot = ind.items().id(key)?.0;
    }
    ind.read_machine(off(OUTPUT), |m| ids.map(|i| m.output.count(i)))
}

fn line(got: Option<[u32; 3]>, want: [u32; 3], prefix: &str) -> String {
    match got {
        Some(n) if n == want => format!(
            "{prefix}ok 解析炉 @{},{},{} 产物 {n:?}",
            CORE.x, CORE.y, CORE.z
        ),
        _ => format!("{prefix}FAIL 解析炉产物应为 {want:?}，实际 {got:?}"),
    }
}

/// 搭一座三级解析炉，供一批料，跑完一批。
pub fn build(game: &mut VoxelGame) -> Result<ZoneReport, String> {
    let mut report = ZoneReport {
        id: "endgame_resolver".into(),
        center: [CORE.x, CORE.y, CORE.z],
        title: "天体解析炉（一份区域样本 600 秒出一批，产出率 70%）".into(),
        lines: Vec::new(),
    };
    goto(game, CORE)?;
    let mut cells: Vec<([i32; 3], &str)> = vec![([0, 0, 0], "resolver_controller_t3")];
    for d in [[1, 0, 1], [1, 0, -1], [-1, 0, 1], [-1, 0, -1], [0, 1, 0]] {
        cells.push((d, "resolver_shell_t3"));
    }
    cells.extend([
        ([0, 0, 1], "resolver_compress_ring_t1"),
        (SAMPLE, "resolver_sample_port"),
        (OUTPUT, "resolver_output_port"),
        (GAS, "resolver_medium_in"),
        (HOT, "resolver_medium_out"),
        ([0, -1, 0], "resolver_energy_port_t5"),
        ([0, -2, 0], "cable_t5"),
        ([1, -2, 0], "cable_t5"),
        ([2, -2, 0], "plasma_turbine_controller_t5"),
    ]);
    for (d, name) in &cells {
        let Some(id) = game.registry().lookup(&format!("base:{name}")) else {
            report.lines.push(format!("FAIL 缺少方块 {name}"));
            return Ok(report);
        };
        goto(game, off(*d))?;
        game.set_block(off(*d), id);
    }
    settle(game, 5);
    refuel(game);
    if !supply(game) {
        report
            .lines
            .push("FAIL 解析炉的样本口或工质口没有放进料".into());
        return Ok(report);
    }
    advance_ms(game, BATCH_MS);
    report.lines.push(line(products(game), [420, 210, 10], ""));
    Ok(report)
}

/// 读档后核对：产物还在，再放一批料，痕量余量接着算。
pub fn verify(game: &mut VoxelGame) -> Result<Vec<String>, String> {
    goto(game, CORE)?;
    settle(game, 5);
    let mut lines = vec![line(products(game), [420, 210, 10], "读档后保留：")];
    refuel(game);
    if !supply(game) {
        lines.push("读档后继续：FAIL 解析炉没有放进料".into());
        return Ok(lines);
    }
    advance_ms(game, BATCH_MS);
    lines.push(line(products(game), [840, 420, 21], "读档后继续："));
    Ok(lines)
}
