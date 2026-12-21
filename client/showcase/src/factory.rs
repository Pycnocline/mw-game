//! 工厂区：配方表里每种有加工配方的设备各搭一个“发电机 - 线缆 - 设备”单元，
//! 灌足原料和燃料，推进游戏时间后确认设备真的在产出。
//!
//! 单元清单取自游戏当前的配方表，不写死设备名：新设备或新配方进入配方表，
//! 下一次生成就自动多一个单元。找不到对应方块、放下后不是机器、或推进后没有任何产出的
//! 设备记为 `FAIL`，由 CI 兜住。

use crate::coverage::parse_pending;
use crate::ctx::{advance_ms, goto, settle};
use crate::ZoneReport;
use mw_play::VoxelGame;
use mw_world::{BlockPos, BlockRegistry};
use std::collections::BTreeMap;

/// 不走机器单元的设备及原因，见 `skip_stations.txt`。
pub const SKIP: &str = include_str!("../skip_stations.txt");

/// 单元之间的间距（沿 z）。
const PITCH: i32 = 3;
/// 每种配料灌多少批。
const BATCHES: u32 = 40;
/// 发电机一次灌煤的份数，灌到装不下为止。
pub const COAL_STEP: u32 = 64;
/// 工厂区西端离原点的距离。
pub const ORIGIN_X: i32 = 24;
/// 工厂区地面以上放置的高度（超平坦地表 64，上面一格）。
pub const PLACE_Y: i32 = 65;

/// 一种设备要验证的内容。
#[derive(Clone, Debug)]
pub struct Cell {
    /// 设备方块短名（不带 `base:`）。
    pub station: String,
    /// 该设备所有加工配方的 (配方标识, 配料物品键与数量, 产物物品键)。
    pub recipes: Vec<RecipeLine>,
}

/// 设备的一条加工配方。
#[derive(Clone, Debug)]
pub struct RecipeLine {
    /// 配方标识。
    pub id: String,
    /// 配料物品键与数量。
    pub inputs: Vec<(String, u32)>,
    /// 产物物品键。
    pub product: String,
}

/// 展示世界里有电源的最高供电档位：四档用富集燃料堆控制器，五档用等离子涡轮控制器（都是单方块的流体发电机，
/// 大型多方块版本在 `mw-mod-powerplant`）。六、七档设备没有同档电源，按五档供电运转。
pub const MAX_POWER_TIER: u8 = 5;

/// 设备的供电档位：取设备名里的 `_t<数字>`，没有按一档，不超过 [`MAX_POWER_TIER`]。
pub fn power_tier(station: &str) -> u8 {
    // 洁净车间四至六档控制器的电口固定是三档（见 `shell_machines.json`），按三档供电。
    if station.starts_with("cleanroom_controller") {
        return 3;
    }
    // 终局机器的名字不带档位后缀：致密压缩机与微粒收集器五档、星核燃料合成器六档（按五档供电）。
    if matches!(
        station,
        "dense_compressor" | "star_fuel_synthesizer" | "particle_collector"
    ) {
        return MAX_POWER_TIER;
    }
    station
        .split('_')
        .find_map(|p| p.strip_prefix('t').and_then(|n| n.parse::<u8>().ok()))
        .unwrap_or(1)
        .clamp(1, MAX_POWER_TIER)
}

/// 某档供电单元的发电机与线缆方块短名：一档燃煤发电机，二档燃料发电机，三档燃烧室（单方块近似的燃料发电机，烧煤），
/// 四档富集燃料堆控制器（烧一档富集液），五档等离子涡轮控制器（烧热等离子）。
pub fn source_blocks(tier: u8) -> (&'static str, &'static str) {
    match tier {
        0 | 1 => ("generator", "cable"),
        2 => ("generator_t2", "cable_t2"),
        3 => ("combustion_chamber_controller_t3", "cable_t3"),
        4 => ("enriched_reactor_controller_t4", "cable_t4"),
        _ => ("plasma_turbine_controller_t5", "cable_t5"),
    }
}

/// 去掉 `skip_stations.txt` 里的设备后、用一档电源就能运转的单元清单。
/// 管线区与万级区只搭一档电源，高档设备单列在工厂区展示。
pub fn machines(game: &VoxelGame) -> Vec<Cell> {
    all_machines(game)
        .into_iter()
        .filter(|c| power_tier(&c.station) == 1)
        .collect()
}

/// 去掉 `skip_stations.txt` 里的设备后的全部单元清单。
pub fn all_machines(game: &VoxelGame) -> Vec<Cell> {
    let skip = parse_pending(SKIP);
    plan(game)
        .into_iter()
        .filter(|c| !skip.contains_key(&c.station))
        .collect()
}

/// 从配方表取出所有设备加工配方，按设备分组。
pub fn plan(game: &VoxelGame) -> Vec<Cell> {
    let items = game.items();
    let mut by: BTreeMap<String, Cell> = BTreeMap::new();
    for r in game.recipes().all() {
        if r.is_grid() {
            continue;
        }
        let name = |id| items.get(id).key.clone();
        let cell = by.entry(r.station.clone()).or_insert_with(|| Cell {
            station: r.station.clone(),
            recipes: Vec::new(),
        });
        let inputs = r
            .ingredients()
            .iter()
            .map(|s| (name(s.item), s.count))
            .collect();
        cell.recipes.push(RecipeLine {
            id: r.id.clone(),
            inputs,
            product: name(r.output.item),
        });
    }
    by.into_values().collect()
}

fn block(game: &VoxelGame, name: &str) -> Option<mw_world::BlockId> {
    game.registry().lookup(&format!("base:{name}"))
}

/// 搭建并验证工厂区。返回报告；单元问题写进报告行，不中断。
pub fn build(
    game: &mut VoxelGame,
    run_ms: u64,
) -> Result<(ZoneReport, Vec<(Cell, BlockPos)>), String> {
    let skip = parse_pending(SKIP);
    let all = plan(game);
    let cells: Vec<Cell> = all
        .iter()
        .filter(|c| !skip.contains_key(&c.station))
        .cloned()
        .collect();
    let center = [ORIGIN_X + 1, PLACE_Y, cells.len() as i32 * PITCH / 2];
    let mut report = ZoneReport {
        id: "factory".into(),
        center,
        title: format!("{} 种设备各一个运转单元（发电机、线缆、设备）", cells.len()),
        lines: skip
            .iter()
            .filter(|(k, _)| all.iter().any(|c| &c.station == *k))
            .map(|(k, why)| format!("skip {k}：{why}"))
            .collect(),
    };
    let mut placed = Vec::new();
    if block(game, "generator").is_none() || block(game, "cable").is_none() {
        return Err("缺少发电机或线缆方块，工厂包未启用？".into());
    }
    for (i, cell) in cells.iter().enumerate() {
        let z = i as i32 * PITCH;
        let gen_at = BlockPos::new(ORIGIN_X, PLACE_Y, z);
        let cable_at = BlockPos::new(ORIGIN_X + 1, PLACE_Y, z);
        let at = BlockPos::new(ORIGIN_X + 2, PLACE_Y, z);
        goto(game, at)?;
        let (gen_name, cable_name) = source_blocks(power_tier(&cell.station));
        let (Some(generator), Some(cable)) = (block(game, gen_name), block(game, cable_name))
        else {
            report.lines.push(format!(
                "FAIL {}：缺少电源方块 {gen_name} 或 {cable_name}",
                cell.station
            ));
            continue;
        };
        let Some(machine) = block(game, &cell.station) else {
            report
                .lines
                .push(format!("FAIL {}：没有同名方块", cell.station));
            continue;
        };
        game.set_block(gen_at, generator);
        game.set_block(cable_at, cable);
        game.set_block(at, machine);
        settle(game, 5);
        let Some(ind) = game.industry() else {
            return Err("工业未装配".into());
        };
        if !ind.is_machine(at) {
            report.lines.push(format!(
                "FAIL {}：放下后不是机器；若属于别的系统，请写进 skip_stations.txt",
                cell.station
            ));
            continue;
        }
        stock(ind, cell, at);
        placed.push((cell.clone(), at));
    }
    advance_ms(game, run_ms);
    for (cell, at) in &placed {
        report.lines.push(verify(game, cell, *at, 0));
    }
    Ok((report, placed))
}

/// 给设备所在单元补足燃料和原料（发电机在设备西侧两格）。
pub fn stock(ind: &mut mw_play::Industry, cell: &Cell, at: BlockPos) {
    let gen_at = BlockPos::new(at.x - 2, at.y, at.z);
    match power_tier(&cell.station) {
        4 => pour_fuel(ind, gen_at, "enriched_fuel_t1"),
        5 => pour_fuel(ind, gen_at, "hot_plasma"),
        _ => {
            for _ in 0..8 {
                if ind.add_fuel(gen_at, "coal", COAL_STEP) == 0 {
                    break;
                }
            }
        }
    }
    // 一台设备只灌一条配方的料：把所有配方的料混在一起，窗口里看不出它在做什么。
    for line in cell.recipes.iter().take(1) {
        // 输出口满了设备会停；展示世界里还没接物流，这里先把成品取走腾位。
        if let Some(item) = ind.items().id(&line.product) {
            ind.with_machine(at, |mach| mach.output.extract(item.0, u32::MAX));
        }
        for (key, n) in &line.inputs {
            let Some(item) = ind.items().id(key) else {
                continue;
            };
            ind.with_machine(at, |mach| mach.input.insert(item.0, n * BATCHES));
        }
    }
}

/// 往流体发电机的输入罐灌满一种燃料流体（罐容量以内）。
fn pour_fuel(ind: &mut mw_play::Industry, source_at: BlockPos, fluid: &str) {
    let Some(id) = ind.shop.fluid_id(fluid) else {
        return;
    };
    ind.with_machine(source_at, |mach| {
        if let Some(tank) = mach.tanks_in.first() {
            let mut tank = tank.write().unwrap_or_else(|e| e.into_inner());
            let room = tank.space();
            let _ = tank.fill(id, room);
        }
    });
}

/// 读设备输出，返回产出的物品键与数量。
pub fn outputs(game: &mut VoxelGame, cell: &Cell, at: BlockPos) -> BTreeMap<String, u32> {
    let mut out = BTreeMap::new();
    let Some(ind) = game.industry() else {
        return out;
    };
    for line in cell.recipes.iter().take(1) {
        let product = &line.product;
        let Some(item) = ind.items().id(product) else {
            continue;
        };
        let n = ind
            .read_machine(at, |mach| mach.output.count(item.0))
            .unwrap_or(0);
        if n > 0 {
            out.insert(product.clone(), n);
        }
    }
    out
}

/// 结果行：有产出为 `ok`，否则 `FAIL`。`before` 是上次已有的总产出，用于验证“还在继续”。
pub fn verify(game: &mut VoxelGame, cell: &Cell, at: BlockPos, before: u32) -> String {
    let made = outputs(game, cell, at);
    let total: u32 = made.values().sum();
    let at_text = format!("{},{},{}", at.x, at.y, at.z);
    if total > before {
        format!("ok {} @{at_text} 产出 {made:?}", cell.station)
    } else {
        format!(
            "FAIL {} @{at_text} 没有新产出（此前 {before}，现在 {total}）",
            cell.station
        )
    }
}
