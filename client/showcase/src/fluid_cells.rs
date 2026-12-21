//! 流体设备单元：电解槽与空分机各搭一个“发电机 - 线缆 - 设备”单元，灌水（空分机不需要）后
//! 确认输出罐里真的有了新流体。
//!
//! 工厂区只看物品配方，流体配方的设备不在其中，所以单独成区。设备与灌料写在 [`CELLS`]，
//! 新增流体设备时在这里加一行；找不到方块、放下后不是机器或输出罐空的记为 `FAIL`。

use crate::ctx::{advance_ms, goto, settle};
use crate::factory::{power_tier, source_blocks, stock, Cell, PLACE_Y};
use crate::ZoneReport;
use mw_play::VoxelGame;
use mw_world::{BlockPos, BlockRegistry};

/// 流体单元区西端离原点的距离，夹在管线区与分拣区之间。
const ORIGIN_X: i32 = 250;
/// 流体单元区沿 z 的起点，错开物流区与管线区的行（它们从 z=0 起搭，同一位置会被后搭的覆盖）。
const ORIGIN_Z: i32 = 1000;
/// 单元之间的间距（沿 z）。
const PITCH: i32 = 3;

/// 一个流体单元：设备短名、要灌进输入罐的流体（没有则不灌）、输出罐应出现的流体。
const CELLS: &[(&str, Option<&str>, &str)] = &[
    ("electrolyzer_t1", Some("water"), "hydrogen"),
    ("electrolyzer_t2", Some("water"), "hydrogen"),
    ("electrolyzer_t3", Some("water"), "hydrogen"),
    ("air_separator_t2", None, "nitrogen"),
    ("air_separator_t3", None, "nitrogen"),
];

fn at(i: usize) -> BlockPos {
    BlockPos::new(ORIGIN_X + 2, PLACE_Y, ORIGIN_Z + i as i32 * PITCH)
}

fn fill(game: &mut VoxelGame, pos: BlockPos, fluid: &str) {
    let Some(ind) = game.industry() else { return };
    let Some(id) = ind.shop.fluid_id(fluid) else {
        return;
    };
    ind.with_machine(pos, |m| {
        if let Some(tank) = m.tanks_in.first() {
            let mut tank = tank.write().unwrap_or_else(|e| e.into_inner());
            let room = tank.space();
            let _ = tank.fill(id, room);
        }
    });
}

/// 搭建并灌料。
pub fn build(game: &mut VoxelGame) -> Result<ZoneReport, String> {
    let mut report = ZoneReport {
        id: "fluid_cells".into(),
        center: [
            ORIGIN_X + 1,
            PLACE_Y,
            ORIGIN_Z + CELLS.len() as i32 * PITCH / 2,
        ],
        title: format!("{} 种流体设备各一个运转单元（电解槽、空分机）", CELLS.len()),
        lines: Vec::new(),
    };
    for (i, (name, water, _)) in CELLS.iter().enumerate() {
        let pos = at(i);
        goto(game, pos)?;
        let (gen_name, cable_name) = source_blocks(power_tier(name));
        let lookup = |n: &str| game.registry().lookup(&format!("base:{n}"));
        let (Some(g), Some(c), Some(m)) = (lookup(gen_name), lookup(cable_name), lookup(name))
        else {
            report
                .lines
                .push(format!("FAIL {name}：缺少设备或电源方块"));
            continue;
        };
        game.set_block(BlockPos::new(pos.x - 2, pos.y, pos.z), g);
        game.set_block(BlockPos::new(pos.x - 1, pos.y, pos.z), c);
        game.set_block(pos, m);
        settle(game, 5);
        let Some(ind) = game.industry() else {
            return Err("工业未装配".into());
        };
        if !ind.is_machine(pos) {
            report.lines.push(format!("FAIL {name}：放下后不是机器"));
            continue;
        }
        let cell = Cell {
            station: (*name).to_owned(),
            recipes: Vec::new(),
        };
        stock(ind, &cell, pos);
        if let Some(w) = water {
            fill(game, pos, w);
        }
    }
    advance_ms(game, 20_000);
    report.lines.extend(verify(game, ""));
    Ok(report)
}

/// 补灌后再推进一段，核对每个设备的输出罐有该出的流体。
pub fn verify(game: &mut VoxelGame, prefix: &str) -> Vec<String> {
    let mut lines = Vec::new();
    for (i, (name, water, out)) in CELLS.iter().enumerate() {
        let pos = at(i);
        let _ = goto(game, pos);
        settle(game, 5);
        let got = game.industry().and_then(|ind| {
            let (f, ml) = ind
                .read_machine(pos, |m| m.tanks_out.first()?.read().ok()?.contents())
                .flatten()?;
            Some((ind.shop.fluid_key(f)?.to_owned(), ml))
        });
        lines.push(match got {
            Some((f, ml)) if f == *out && ml > 0 => format!(
                "{prefix}ok {name} @{},{},{} 输出 {f} {ml} 毫升",
                pos.x, pos.y, pos.z
            ),
            other => format!("{prefix}FAIL {name} 输出罐应有 {out}，实际 {other:?}"),
        });
        let _ = water;
    }
    lines
}
