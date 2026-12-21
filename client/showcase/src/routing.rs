//! 调度分区：一个仓库节点供货，两个请求节点各自维持一种物品的库存。
//!
//! 主管沿 x 方向铺开，仓库节点在西端；两个请求节点各贴在主管旁和自己的箱子上，
//! 分别维持 12 件铜粉、12 件铁粉。布局只用相邻方块，设置经 `configure_pipe`，
//! 与窗口提交的是同一条命令文本。验证里从请求箱取走几件，调度网应补回目标数。

mod disk;
mod remote;

use crate::ctx::{advance_ms, goto, put, revive, settle, wait_loaded};
use crate::ZoneReport;
use mw_items::ItemStack;
use mw_play::VoxelGame;
use mw_world::{BlockPos, BlockRegistry};

/// 分区西端（仓库箱所在列）。
pub const ORIGIN_X: i32 = 360;
const Y: i32 = 65;
const STOCK: u32 = 40;
const TARGET: u32 = 12;
/// 两个请求节点：主管上的 x 偏移、在主管哪一侧（-1 或 +1）、维持的物品。
const ASKERS: [(i32, i32, &str); 2] = [(4, -1, "copper_dust"), (8, 1, "iron_dust")];
const STOCKED: [&str; 2] = ["copper_dust", "iron_dust"];

fn at(dx: i32) -> BlockPos {
    BlockPos::new(ORIGIN_X + dx, Y, 0)
}

fn side(dx: i32, dz: i32) -> BlockPos {
    BlockPos::new(ORIGIN_X + dx, Y, dz)
}

/// 请求节点和它的箱子。
fn asker(dx: i32, dz: i32) -> (BlockPos, BlockPos) {
    (side(dx, dz), side(dx, dz * 2))
}

fn item(game: &mut VoxelGame, key: &str) -> Result<mw_items::ItemId, String> {
    game.industry()
        .and_then(|i| i.items().id(key))
        .ok_or_else(|| format!("缺少物品 {key}"))
}

fn count(game: &mut VoxelGame, chest: BlockPos, key: &str) -> Result<u32, String> {
    let id = item(game, key)?;
    let c = game.chest_at(chest).ok_or("终点不是箱子")?;
    let n = c.read().map_err(|_| "箱子被占用")?.count_of(id.0);
    Ok(n)
}

/// 搭好分区、设置模块、给仓库放货并推进，核对两个请求箱补到目标数。
pub fn build(game: &mut VoxelGame) -> Result<ZoneReport, String> {
    let mut report = ZoneReport {
        id: "routing".into(),
        center: [ORIGIN_X + 5, Y, 0],
        title: "调度网：仓库节点供货，请求节点按目标数自动补货".into(),
        lines: Vec::new(),
    };
    revive(game);
    goto(game, at(0))?;
    wait_loaded(game, at(10))?;
    let mut cells = vec![(at(0), "chest"), (at(1), "route_node")];
    cells.extend((2..=9).map(|x| (at(x), "pipe_t0")));
    for (dx, dz, _) in ASKERS {
        let (node, chest) = asker(dx, dz);
        cells.extend([(node, "route_node"), (chest, "chest")]);
    }
    for (p, name) in cells {
        let id = game
            .registry()
            .lookup(&format!("base:{name}"))
            .ok_or(format!("缺少方块 {name}"))?;
        put(game, p, id)?;
    }
    settle(game, 5);
    game.configure_pipe(at(1), "route:add:supply:*:0")?;
    for (dx, dz, key) in ASKERS {
        let (node, _) = asker(dx, dz);
        game.configure_pipe(node, &format!("route:add:maintain:{key}:{TARGET}"))?;
    }
    settle(game, 5);
    for key in STOCKED {
        let id = item(game, key)?;
        let c = game.chest_at(at(0)).ok_or("仓库不是箱子")?;
        c.write()
            .map_err(|_| "箱子被占用")?
            .give(ItemStack::new(id, STOCK));
    }
    advance_ms(game, 60_000);
    report.lines.extend(check(game, "")?);
    report.lines.push(disk::build(game)?);
    report.lines.push(remote::build(game)?);
    Ok(report)
}

/// 每个请求箱正好补到目标数，别的物品一件没有。
pub fn check(game: &mut VoxelGame, label: &str) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    goto(game, at(1))?;
    for (dx, dz, key) in ASKERS {
        let (_, chest) = asker(dx, dz);
        let own = count(game, chest, key)?;
        let other = STOCKED
            .iter()
            .filter(|k| **k != key)
            .copied()
            .next()
            .unwrap_or(key);
        let alien = count(game, chest, other)?;
        out.push(format!(
            "{} {label}请求节点维持 {key}：{own}/{TARGET}，别的物品 {alien}",
            if own == TARGET && alien == 0 {
                "ok"
            } else {
                "FAIL"
            }
        ));
    }
    Ok(out)
}

/// 读档后从请求箱取走几件，调度网应补回目标数。
pub fn verify(game: &mut VoxelGame) -> Result<Vec<String>, String> {
    goto(game, at(1))?;
    // 两个请求箱分属主管北侧和东侧的区块。存档能直接读到库存，补货还要等管网接通。
    for (dx, dz, _) in ASKERS {
        wait_loaded(game, asker(dx, dz).1)?;
    }
    settle(game, 30);
    let (_, chest) = asker(ASKERS[0].0, ASKERS[0].1);
    let id = item(game, ASKERS[0].2)?;
    {
        let c = game.chest_at(chest).ok_or("请求箱不是箱子")?;
        let mut c = c.write().map_err(|_| "箱子被占用")?;
        c.take(4, &|i| i == id.0);
    }
    advance_ms(game, 30_000);
    let mut out = check(game, "读档后：")?;
    out.push(disk::verify(game)?);
    out.push(remote::verify(game)?);
    let refilled = count(game, chest, ASKERS[0].2)?;
    out.push(format!(
        "{} 取走 4 件后调度网补货：{refilled}/{TARGET}",
        if refilled == TARGET { "ok" } else { "FAIL" }
    ));
    Ok(out)
}

#[cfg(test)]
mod tests;
