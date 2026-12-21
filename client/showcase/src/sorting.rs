//! 分拣分区：箱子里的混合货物经岔口分到不同的箱子。
//!
//! - 第一排：三向分拣口，名单把铜粉、铁粉、煤各送到自己的出口，三只终点箱各收一种。
//! - 第二排：没有名单的二向岔口，货物轮流分给两只终点箱。
//!
//! 管网是纯物流，不需要电。布局只用相邻方块（箱子、物品管、岔口），和玩家手搭的一样；
//! 名单经 `configure_pipe` 设置，与窗口里提交的是同一条命令文本。

use crate::ctx::{advance_ms, goto, put, revive, settle, wait_loaded};
use crate::ZoneReport;
use mw_items::ItemStack;
use mw_play::VoxelGame;
use mw_world::{BlockPos, BlockRegistry};

/// 分区西端（源箱子所在列）。
pub const ORIGIN_X: i32 = 310;
const Y: i32 = 65;
/// 两排之间的间隔。
const ROW_GAP: i32 = 10;
/// 每种货物放进源箱的件数。
const STOCK: u32 = 24;
/// 分拣排的三种货物，依次对应 0、1、2 号出口。
const SORTED: [&str; 3] = ["copper_dust", "iron_dust", "coal"];
/// 轮流分配的货物。
const EVEN: &str = "copper_dust";

fn at(dx: i32, z: i32) -> BlockPos {
    BlockPos::new(ORIGIN_X + dx, Y, z)
}

/// 三向分拣排的各格：源箱、入口管、分拣口、出口 0/1/2 的管与终点箱。
/// 出口按坐标先后编号：z 小的先，其次 z 大，最后沿 x 方向继续的那条。
struct Row {
    source: BlockPos,
    fork: BlockPos,
    sinks: Vec<BlockPos>,
}

fn layout(z: i32, exits: usize) -> (Row, Vec<(BlockPos, &'static str)>) {
    let mut cells = vec![
        (at(0, z), "chest"),
        (at(1, z), "pipe_t0"),
        (
            at(2, z),
            if exits == 3 {
                "pipe_sorter"
            } else {
                "pipe_fork"
            },
        ),
        (at(2, z - 1), "pipe_t0"),
        (at(2, z - 2), "chest"),
        (at(2, z + 1), "pipe_t0"),
        (at(2, z + 2), "chest"),
    ];
    let mut sinks = vec![at(2, z - 2), at(2, z + 2)];
    if exits == 3 {
        cells.extend([
            (at(3, z), "pipe_t0"),
            (at(4, z), "pipe_t0"),
            (at(5, z), "chest"),
        ]);
        sinks.push(at(5, z));
    }
    (
        Row {
            source: at(0, z),
            fork: at(2, z),
            sinks,
        },
        cells,
    )
}

/// 两排的中心行号。
fn rows() -> [(i32, usize); 2] {
    [(0, 3), (ROW_GAP, 2)]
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

fn stock(game: &mut VoxelGame, source: BlockPos, keys: &[&str]) -> Result<(), String> {
    for key in keys {
        let id = item(game, key)?;
        let c = game.chest_at(source).ok_or("源头不是箱子")?;
        c.write()
            .map_err(|_| "箱子被占用")?
            .give(ItemStack::new(id, STOCK));
    }
    Ok(())
}

/// 搭两排并推进，核对各终点箱的收货。
pub fn build(game: &mut VoxelGame) -> Result<ZoneReport, String> {
    let mut report = ZoneReport {
        id: "sorting".into(),
        center: [ORIGIN_X + 2, Y, ROW_GAP / 2],
        title: "箱子经分拣口与岔口分到不同的箱子（名单分拣、轮流分配）".into(),
        lines: Vec::new(),
    };
    for (z, exits) in rows() {
        revive(game);
        goto(game, at(0, z))?;
        wait_loaded(game, at(5, z + 2))?;
        wait_loaded(game, at(5, z - 2))?;
        let (row, cells) = layout(z, exits);
        for (p, name) in cells {
            let id = game
                .registry()
                .lookup(&format!("base:{name}"))
                .ok_or(format!("缺少方块 {name}"))?;
            put(game, p, id)?;
        }
        settle(game, 5);
        if exits == 3 {
            for (n, key) in SORTED.iter().enumerate() {
                game.configure_pipe(row.fork, &format!("list:{n}:{key}"))?;
            }
            settle(game, 5);
            stock(game, row.source, &SORTED)?;
        } else {
            stock(game, row.source, &[EVEN])?;
        }
        advance_ms(game, 60_000);
    }
    report.lines.extend(check(game, "")?);
    Ok(report)
}

/// 分拣排：每只终点箱只有自己那一种货；轮流排：两只终点箱都收到货，合计不超过放入量。
pub fn check(game: &mut VoxelGame, label: &str) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    for (z, exits) in rows() {
        let (row, _) = layout(z, exits);
        goto(game, row.fork)?;
        if exits == 3 {
            for (n, sink) in row.sinks.iter().enumerate() {
                let mut got = Vec::new();
                for key in SORTED {
                    got.push((key, count(game, *sink, key)?));
                }
                let ok = got.iter().all(|(k, c)| (*k == SORTED[n]) == (*c > 0));
                out.push(format!(
                    "{} {label}分拣口 {n} 号出口只收 {}：{got:?}",
                    if ok { "ok" } else { "FAIL" },
                    SORTED[n]
                ));
            }
        } else {
            let (a, b) = (
                count(game, row.sinks[0], EVEN)?,
                count(game, row.sinks[1], EVEN)?,
            );
            let ok = a > 0 && b > 0 && a + b <= STOCK * 2;
            out.push(format!(
                "{} {label}岔口轮流分配 {EVEN}：两只终点箱 {a} 与 {b}",
                if ok { "ok" } else { "FAIL" }
            ));
        }
    }
    Ok(out)
}

/// 读档后再往源箱放一批，推进后终点箱应继续增加（名单与在途货物随存档保存）。
pub fn verify(game: &mut VoxelGame) -> Result<Vec<String>, String> {
    let mut before = Vec::new();
    for (z, exits) in rows() {
        let (row, _) = layout(z, exits);
        goto(game, row.fork)?;
        settle(game, 30);
        let keys: &[&str] = if exits == 3 { &SORTED } else { &[EVEN] };
        let mut sum = 0;
        for sink in &row.sinks {
            for key in keys {
                sum += count(game, *sink, key)?;
            }
        }
        before.push(sum);
        stock(game, row.source, keys)?;
    }
    advance_ms(game, 60_000);
    let mut out = Vec::new();
    for ((z, exits), b) in rows().into_iter().zip(before) {
        let (row, _) = layout(z, exits);
        goto(game, row.fork)?;
        let keys: &[&str] = if exits == 3 { &SORTED } else { &[EVEN] };
        let mut sum = 0;
        for sink in &row.sinks {
            for key in keys {
                sum += count(game, *sink, key)?;
            }
        }
        out.push(format!(
            "{} 读档后{}继续送货：终点箱合计 {b} → {sum}",
            if sum > b { "ok" } else { "FAIL" },
            if exits == 3 { "分拣口" } else { "岔口" }
        ));
    }
    out.extend(check(game, "读档后：")?);
    Ok(out)
}
