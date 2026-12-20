//! 物流分区：两台设备之间用物品管相连，上游的产物经管道送进下游，下游据此产出。
//!
//! 链路从配方表自动派生：设备 A 的某条配方产出 X，设备 B 的某条配方用 X 做配料，
//! 每对 (A, B) 搭一条线，A、B 各配发电机。B 的其他配料直接灌进去，只有 X 靠管道送来。

use crate::ctx::{advance_ms, goto, put, revive, settle, wait_loaded};
use crate::factory::{machines, COAL_STEP};
use crate::ZoneReport;
use mw_play::VoxelGame;
use mw_world::{BlockPos, BlockRegistry};
use std::collections::BTreeSet;

/// 物流区西端。
pub const ORIGIN_X: i32 = 190;
const Y: i32 = 65;
const PITCH: i32 = 3;
/// 最多搭几条线，防止配方一多世界无限变大。
const MAX_LINES: usize = 8;
const BATCHES: u32 = 40;
const PIPES: i32 = 2;

/// 一条设备到设备的线。
#[derive(Clone, Debug)]
pub struct Line {
    /// 上游设备。
    pub from: String,
    /// 下游设备。
    pub to: String,
    /// 沿管道传送的物品键。
    pub item: String,
    /// 上游配料，下游其余配料，下游产物。
    pub up_inputs: Vec<(String, u32)>,
    /// 下游除传送物之外的配料。
    pub down_inputs: Vec<(String, u32)>,
    /// 下游产物。
    pub product: String,
    /// 下游配方标识。
    pub recipe: String,
    /// 下游设备位置，搭好后填入。
    pub at: Option<BlockPos>,
}

/// 从配方表派生线路。
pub fn derive(game: &VoxelGame) -> Vec<Line> {
    let cells = machines(game);
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for a in &cells {
        for (i, ra) in a.recipes.iter().enumerate() {
            // 机器按配方表顺序取第一条配料够的配方：排在前面且配料被覆盖的配方会抢走投料，
            // 这条线上游产不出传送物，不适合做自动核对（同一种锭既能出齿轮又能出管）。
            let shadowed = a.recipes[..i].iter().any(|r| {
                r.product != ra.product
                    && r.inputs
                        .iter()
                        .all(|(k, _)| ra.inputs.iter().any(|(k2, _)| k2 == k))
            });
            if shadowed {
                continue;
            }
            for b in cells.iter().filter(|b| b.station != a.station) {
                for rb in &b.recipes {
                    let Some(item) = rb.inputs.iter().find(|(k, _)| *k == ra.product) else {
                        continue;
                    };
                    if !seen.insert((a.station.clone(), b.station.clone())) {
                        continue;
                    }
                    out.push(Line {
                        from: a.station.clone(),
                        to: b.station.clone(),
                        item: item.0.clone(),
                        up_inputs: ra.inputs.clone(),
                        down_inputs: rb
                            .inputs
                            .iter()
                            .filter(|(k, _)| *k != item.0)
                            .cloned()
                            .collect(),
                        product: rb.product.clone(),
                        recipe: rb.id.clone(),
                        at: None,
                    });
                }
            }
        }
    }
    out.truncate(MAX_LINES);
    out
}

fn fuel(game: &mut VoxelGame, gen: BlockPos) {
    if let Some(ind) = game.industry() {
        for _ in 0..8 {
            if ind.add_fuel(gen, "coal", COAL_STEP) == 0 {
                break;
            }
        }
    }
}

fn seed(game: &mut VoxelGame, at: BlockPos, inputs: &[(String, u32)]) {
    let Some(ind) = game.industry() else { return };
    for (key, n) in inputs {
        if let Some(item) = ind.items().id(key) {
            ind.with_machine(at, |mach| mach.input.insert(item.0, n * BATCHES));
        }
    }
}

/// 搭线并推进，核对下游产出。
pub fn build(game: &mut VoxelGame) -> Result<(ZoneReport, Vec<Line>), String> {
    let mut lines = derive(game);
    let mut report = ZoneReport {
        id: "lines".into(),
        center: [ORIGIN_X, Y, lines.len() as i32 * PITCH / 2],
        title: format!("{} 条设备间物品管线", lines.len()),
        lines: Vec::new(),
    };
    let name = |g: &VoxelGame, n: &str| {
        g.registry()
            .lookup(&format!("base:{n}"))
            .ok_or(format!("缺少方块 {n}"))
    };
    let (generator, cable, pipe) = (
        name(game, "generator")?,
        name(game, "cable")?,
        name(game, "pipe_t0")?,
    );
    for (i, line) in lines.iter_mut().enumerate() {
        let z = i as i32 * PITCH;
        let x = |d: i32| BlockPos::new(ORIGIN_X + d, Y, z);
        revive(game);
        goto(game, x(0))?;
        wait_loaded(game, x(5 + PIPES))?;
        let (up, down) = (name(game, &line.from)?, name(game, &line.to)?);
        let layout = [(0, generator), (1, cable), (2, up)];
        for (d, b) in layout {
            put(game, x(d), b)?;
        }
        for p in 0..PIPES {
            put(game, x(3 + p), pipe)?;
        }
        put(game, x(3 + PIPES), down)?;
        put(game, x(4 + PIPES), cable)?;
        put(game, x(5 + PIPES), generator)?;
        settle(game, 5);
        fuel(game, x(0));
        fuel(game, x(5 + PIPES));
        seed(game, x(2), &line.up_inputs);
        seed(game, x(3 + PIPES), &line.down_inputs);
        line.at = Some(x(3 + PIPES));
        // 人在线路旁边推进，保证这条线所在区块一直在模拟范围内。
        advance_ms(game, 45_000);
        report.lines.push(check(game, line, ""));
    }
    Ok((report, lines))
}

/// 下游产物有产出即为通过。
pub fn check(game: &mut VoxelGame, line: &Line, label: &str) -> String {
    let Some(at) = line.at else {
        return format!("FAIL {label}{}→{} 未搭建", line.from, line.to);
    };
    let n = game
        .industry()
        .and_then(|ind| {
            let id = ind.items().id(&line.product)?;
            ind.read_machine(at, |mach| mach.output.count(id.0))
        })
        .unwrap_or(0);
    if n > 0 {
        format!(
            "ok {label}{}→{}（经管道送 {}）产出 {} ×{n}",
            line.from, line.to, line.item, line.product
        )
    } else {
        let have = |game: &mut VoxelGame, p: BlockPos, key: &str, out: bool| {
            let ind = game.industry()?;
            let id = ind.items().id(key)?;
            ind.read_machine(p, |m| {
                if out {
                    m.output.count(id.0)
                } else {
                    m.input.count(id.0)
                }
            })
        };
        let (ux, dx) = (BlockPos::new(at.x - 1 - PIPES, at.y, at.z), at);
        let (up_out, down_in) = (
            have(game, ux, &line.item, true),
            have(game, dx, &line.item, false),
        );
        format!(
            "FAIL {label}{}→{}（经管道送 {}）下游没有产出 {}（配方 {}，上游存货 {up_out:?}，下游收到 {down_in:?}）",
            line.from, line.to, line.item, line.product, line.recipe
        )
    }
}

/// 读档后补燃料再推进一段，下游仍应有产出（先取走旧成品）。
pub fn verify(game: &mut VoxelGame, lines: &[Line]) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    for line in lines {
        let Some(at) = line.at else { continue };
        goto(game, at)?;
        wait_loaded(game, BlockPos::new(ORIGIN_X, Y, at.z))?;
        settle(game, 30);
        fuel(game, BlockPos::new(ORIGIN_X, Y, at.z));
        fuel(game, BlockPos::new(ORIGIN_X + 5 + PIPES, Y, at.z));
        seed(game, BlockPos::new(ORIGIN_X + 2, Y, at.z), &line.up_inputs);
        seed(game, at, &line.down_inputs);
        if let Some(ind) = game.industry() {
            if let Some(id) = ind.items().id(&line.product) {
                ind.with_machine(at, |mach| mach.output.extract(id.0, u32::MAX));
            }
        }
        advance_ms(game, 20_000);
        out.push(check(game, line, "读档后："));
    }
    Ok(out)
}
