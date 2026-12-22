//! 蜂场分区：一座带延寿与增产蜂框的木蜂箱，一座带筛粉模块的工业蜂场，各放一只原野蜂王。
//!
//! 期望值由规则独立推导：周期 20 秒，原野蜂每周期 0.4 件蜂巢，寿命 12 周期。
//! 木蜂箱：延寿蜂框 +4 周期共 16 周期，基础 16×0.4=6.4 取 6，增产蜂框再加 16×0.08=1.28 取 1，合计 7。
//! 工业蜂场：12 周期，蜂巢 12×0.4=4.8 取 4，筛粉模块下花粉团 12×0.6=7.2 取 7。
//! 蜂箱经站点宿主托管，命令走 [`VoxelGame::site_command`]，读数走 [`VoxelGame::apiary_view`]。

use crate::ctx::{advance_ms, goto, settle};
use crate::factory::PLACE_Y;
use crate::ZoneReport;
use mw_items::PlayerInv;
use mw_play::{parse_take, VoxelGame, APIARY_SITES_ID, INDUSTRIAL_BLOCK, WOOD_BLOCK};
use mw_world::{BlockPos, BlockRegistry};

const ORIGIN_X: i32 = 250;
/// 与流体单元区（z=1000 起）错开。
const ORIGIN_Z: i32 = 2000;

fn wood() -> BlockPos {
    BlockPos::new(ORIGIN_X + 2, PLACE_Y, ORIGIN_Z)
}
fn industrial() -> BlockPos {
    BlockPos::new(ORIGIN_X + 2, PLACE_Y, ORIGIN_Z + 3)
}

/// 搭建、下命令并推进到蜂王寿终。
pub fn build(game: &mut VoxelGame) -> Result<ZoneReport, String> {
    let mut report = ZoneReport {
        id: "apiary".into(),
        center: [ORIGIN_X + 2, PLACE_Y, ORIGIN_Z + 1],
        title: "木蜂箱（延寿、增产蜂框）与工业蜂场（筛粉模块）各一座".into(),
        lines: Vec::new(),
    };
    for (pos, name) in [(wood(), WOOD_BLOCK), (industrial(), INDUSTRIAL_BLOCK)] {
        goto(game, pos)?;
        let Some(id) = game.registry().lookup(name) else {
            report.lines.push(format!("FAIL 缺少方块 {name}"));
            continue;
        };
        game.set_block(pos, id);
        if pos == industrial() {
            power(game)?;
        }
        settle(game, 5);
        let cmds: &[(&str, &str)] = if pos == wood() {
            &[
                ("frame", "add life"),
                ("frame", "add yield"),
                ("queen", "field field"),
            ]
        } else {
            &[
                ("apiary", "module add sieve"),
                ("apiary", "queen field field"),
            ]
        };
        for (op, args) in cmds {
            if let Err(e) = game.site_command(APIARY_SITES_ID, op, pos, args) {
                report
                    .lines
                    .push(format!("FAIL {name} 命令 {op} {args}：{e}"));
            }
        }
    }
    advance_ms(game, 340_000);
    report.lines.extend(verify(game, ""));
    report.lines.push(match round_trip(game) {
        Ok(()) => "ok 木蜂箱后代取成个体物品后原样放回".into(),
        Err(e) => format!("FAIL 蜂个体往返：{e}"),
    });
    Ok(report)
}

fn generator() -> BlockPos {
    BlockPos::new(ORIGIN_X + 1, PLACE_Y - 1, ORIGIN_Z + 3)
}

/// 工业蜂场脚下铺线缆，旁边放一台烧煤发电机。
fn power(game: &mut VoxelGame) -> Result<(), String> {
    let p = industrial();
    for (pos, name) in [
        (generator(), "base:generator"),
        (BlockPos::new(p.x, p.y - 1, p.z), "base:cable"),
    ] {
        let id = game.registry().lookup(name);
        game.set_block(pos, id.ok_or(format!("缺少方块 {name}"))?);
    }
    settle(game, 5);
    if let Some(ind) = game.industry() {
        for _ in 0..8 {
            if ind.add_fuel(generator(), "coal", 8) == 0 {
                break;
            }
        }
    }
    Ok(())
}

/// 取一只雌蜂后代进空背包再放回，后代数应复原。
fn round_trip(game: &mut VoxelGame) -> Result<(), String> {
    goto(game, wood())?;
    settle(game, 5);
    let before = offspring(game)?;
    let mut inv = PlayerInv::new();
    game.apiary_take_bee(wood(), true, &mut inv)?;
    let slot = (0..inv.inv.len())
        .find(|i| inv.inv.get(*i).is_some())
        .ok_or("背包里没有蜂")?;
    game.apiary_put_bee(wood(), slot, &mut inv)?;
    match offspring(game)? {
        n if n == before && inv.inv.get(slot).is_none() => Ok(()),
        n => Err(format!("后代应为 {before}，实际 {n}")),
    }
}

fn offspring(game: &mut VoxelGame) -> Result<usize, String> {
    Ok(game.apiary_view(wood()).ok_or("没有站点")?.offspring.len())
}

/// 蜂箱里还没出货的加上出货盘里的件数。
fn count(game: &mut VoxelGame, pos: BlockPos, item: &str) -> Option<u32> {
    let held = game
        .apiary_view(pos)?
        .outputs
        .get(item)
        .copied()
        .unwrap_or(0);
    let name = item.strip_prefix("base:").unwrap_or(item);
    let shelf: u32 = game
        .site_page_at(pos)?
        .actions
        .iter()
        .filter_map(|a| parse_take(&a.key))
        .filter_map(|(i, n)| (i == name).then_some(n))
        .sum();
    Some(held + shelf)
}

/// 核对两座蜂箱的产出，读档后再调一次同样成立。
pub fn verify(game: &mut VoxelGame, prefix: &str) -> Vec<String> {
    let mut lines = Vec::new();
    for (name, pos, item, want) in [
        ("木蜂箱", wood(), "base:comb_field", 7),
        ("工业蜂场", industrial(), "base:comb_field", 4),
        ("工业蜂场", industrial(), "base:pollen_cluster", 7),
    ] {
        let _ = goto(game, pos);
        settle(game, 5);
        let got = count(game, pos, item);
        lines.push(if got == Some(want) {
            format!(
                "{prefix}ok {name} @{},{},{} {item} {want}",
                pos.x, pos.y, pos.z
            )
        } else {
            format!("{prefix}FAIL {name} {item} 应为 {want}，实际 {got:?}")
        });
    }
    lines
}
