//! 冶炼分区：矿箱经物品管进冶炼炉的入口口，批完成后热锭从出料口经管进二档冷却器，
//! 冷却器耗冷却液出冷锭。三节炉膛要成形、热锭要出炉、冷却器要出锭，存档重读后继续才算通过。
//!
//! 账目依据（分片 README 与 balance.rs）：每批耗 3 块矿、出 2 块热锭，升温约 10 秒，
//! 一批 4 秒；冷却器每块热锭 5 秒。布局与 `client/play` 的 `smelter_io` 测试相同。

use crate::ctx::{advance_ms, goto, put, revive, settle, wait_loaded};
use crate::looks;
use crate::ZoneReport;
use mw_items::ItemStack;
use mw_play::VoxelGame;
use mw_runtime::RawCmd;
use mw_world::{BlockPos, BlockRegistry};

/// 控制器西侧的可空口位与烟囱也参与成形检查，含这些格的整条线在同一区块（x 304..314、z 16..22）。
pub const AT: BlockPos = BlockPos {
    x: 305,
    y: 66,
    z: 19,
};

/// 批数：6 块铁矿加 3 块铜矿，三批。
const BATCHES: u32 = 3;

fn at(d: [i32; 3]) -> BlockPos {
    AT.offset(d)
}

fn visit(game: &mut VoxelGame) -> Result<(), String> {
    goto(game, AT)?;
    // 结构检查须读到西邻区块里的空气。区块没到时，即使端口可空也不能下单。
    wait_loaded(game, at([-1, 0, 0]))
}

fn block(game: &mut VoxelGame, d: [i32; 3], key: &str) -> Result<(), String> {
    let id = game
        .registry()
        .lookup(&format!("base:{key}"))
        .ok_or(format!("缺少方块 {key}"))?;
    put(game, at(d), id)
}

fn command(g: &VoxelGame, op: u64, verb: &str, params: &str) -> Result<RawCmd, String> {
    Ok(RawCmd {
        player: 1,
        op,
        expected_revision: g
            .production_revision("base:machine")
            .ok_or("缺少生产模块")?,
        target: "base:machine".into(),
        payload: format!("{verb} {} {} {} {params}", AT.x, AT.y, AT.z).into_bytes(),
    })
}

/// 搭炉膛、矿箱与冷却器，灌料开火。
pub fn build(game: &mut VoxelGame) -> Result<ZoneReport, String> {
    let mut report = ZoneReport {
        id: "smelting".into(),
        center: [AT.x, AT.y, AT.z],
        title: "冶炼炉加冷却器：矿箱进料、热锭出炉、冷却器出锭".into(),
        lines: Vec::new(),
    };
    revive(game);
    visit(game)?;
    block(game, [0, 0, 0], "smelter_controller_t1")?;
    for (d, key) in [
        ([0, 1, 0], "shell_t1"),
        ([0, -1, 0], "shell_t1"),
        ([0, 0, -1], "port_item_in"),
        ([4, 0, 0], "port_item_out"),
        ([0, 0, 1], "port_energy_t1"),
        ([0, 0, 2], "cable"),
        ([0, 0, 3], "generator"),
        ([0, 0, -3], "chest"),
        ([0, 0, -2], "pipe_t0"),
        ([5, 0, 0], "pipe_t0"),
        ([6, 0, 0], "pipe_t0"),
        ([7, 0, 0], "cooler_t2"),
        ([7, 0, 1], "cable_t2"),
        ([7, 0, 2], "generator_t2"),
        ([8, 0, 0], "fluid_pipe_t0"),
        ([9, 0, 0], "tank"),
    ] {
        block(game, d, key)?;
    }
    for k in 1..=3 {
        block(game, [k, 0, 0], "smelter_chamber")?;
        for d in [[k, 1, 0], [k, -1, 0], [k, 0, 1], [k, 0, -1]] {
            block(game, d, "shell_t1")?;
        }
    }
    settle(game, 5);
    if !game.set_arrow(at([6, 0, 0]), at([7, 0, 0])) {
        report.lines.push("FAIL 物品管接不上冷却器".into());
    }
    let coolant = game
        .industry()
        .and_then(|ind| ind.shop.fluid_id("coolant"))
        .ok_or("缺少冷却液")?;
    game.tank_at(at([9, 0, 0]))
        .ok_or("缺少冷却液罐")?
        .write()
        .map_err(|e| e.to_string())?
        .fill(coolant, 1000)
        .map_err(|e| format!("{e:?}"))?;
    fuel(game);
    stock(game)?;
    for (op, verb, params) in [
        (1001, "furnace_bricks", "1".to_string()),
        (1002, "furnace_order", format!("{BATCHES} 1000")),
    ] {
        let cmd = command(game, op, verb, &params)?;
        if let Err(e) = game.production_command(cmd) {
            report.lines.push(format!("FAIL 命令 {verb} 被拒绝：{e:?}"));
        }
    }
    advance_ms(game, 90_000);
    report.lines.push(check(game, ""));
    report
        .lines
        .extend(looks::check_formed(game, &[("冶炼控制器", AT)]));
    Ok(report)
}

fn fuel(game: &mut VoxelGame) {
    if let Some(ind) = game.industry() {
        for d in [[0, 0, 3], [7, 0, 2]] {
            ind.add_fuel(at(d), "coal", 64);
        }
    }
}

fn stock(game: &mut VoxelGame) -> Result<(), String> {
    let chest = game.chest_at(at([0, 0, -3])).ok_or("缺少矿箱")?;
    for (key, n) in [("iron_ore", 6), ("copper_ore", 3)] {
        let id = game.items().id(key).ok_or(format!("缺少物品 {key}"))?;
        chest
            .write()
            .map_err(|e| e.to_string())?
            .give(ItemStack::new(id, n));
    }
    Ok(())
}

fn count(game: &mut VoxelGame, d: [i32; 3], out: bool, key: &str) -> u32 {
    let Some(id) = game.items().id(key).map(|i| i.0) else {
        return 0;
    };
    game.industry()
        .and_then(|ind| {
            ind.with_machine(at(d), |m| {
                if out {
                    m.output.count(id)
                } else {
                    m.input.count(id)
                }
            })
        })
        .unwrap_or(0)
}

fn cold(game: &mut VoxelGame) -> u32 {
    count(game, [7, 0, 0], true, "iron_ingot") + count(game, [7, 0, 0], true, "copper_ingot")
}

/// 炉膛成形、已交付批数、冷却器已出冷锭为通过。
pub fn check(game: &mut VoxelGame, label: &str) -> String {
    let s = game.production_snapshot();
    let delivered = s
        .furnaces
        .iter()
        .find(|f| f.pos == AT)
        .map_or(0, |f| f.delivered);
    let ingots = cold(game);
    if s.structures.formed >= 1 && delivered > 0 && ingots > 0 {
        format!("ok {label}炉膛已成形，交付 {delivered} 批，冷却器累计 {ingots} 块冷锭")
    } else {
        format!(
            "FAIL {label}炉膛 成形={} 交付={delivered} 冷锭={ingots}",
            s.structures.formed
        )
    }
}

/// 读档后再灌一轮料，冷锭数要继续增加。
pub fn verify(game: &mut VoxelGame) -> Result<String, String> {
    visit(game)?;
    settle(game, 30);
    let before = cold(game);
    fuel(game);
    stock(game)?;
    for (op, verb, params) in [
        (1101, "furnace_bricks", "1".to_string()),
        (1102, "furnace_order", format!("{BATCHES} 1000")),
    ] {
        let cmd = command(game, op, verb, &params)?;
        let _ = game.production_command(cmd);
    }
    advance_ms(game, 90_000);
    let now = cold(game);
    Ok(if now > before {
        format!("ok 读档后冷锭 {before} → {now}")
    } else {
        format!("FAIL 读档后冷锭没有增加（{before} → {now}）")
    })
}
