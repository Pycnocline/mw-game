//! 农区分区：鱼塘、苗圃、温室和农场管理器各一座，经站点宿主托管。
//!
//! 期望值由规则独立推导：鱼塘周期 360 秒、每条鱼耗 1/4 份饲料，只喂 1/4 份，推进 370 秒后恰好 1 条；
//! 苗圃周期 180 秒，装一对树苗、浇 1/4 份水后恰好出 1 株。农场管理器内场 3×3 共 9 格，给 9 份肥，
//! 每格至少收一次小麦，所以至少 9 件。温室里种一株小麦，只核对收获仓不为空。

use crate::ctx::{advance_ms, goto, settle};
use crate::factory::PLACE_Y;
use crate::ZoneReport;
use mw_play::{parse_take, SiteValue, VoxelGame};
use mw_world::{BlockPos, BlockRegistry};

const ORIGIN_X: i32 = 250;
/// 与蜂场区（z=2000 起）等错开。
const ORIGIN_Z: i32 = 6000;
const DEVICES: &str = "base:farm_devices";
const GREENHOUSES: &str = "base:greenhouses";
const MANAGERS: &str = "base:farm_managers";

fn at(dx: i32, dz: i32) -> BlockPos {
    BlockPos::new(ORIGIN_X + dx, PLACE_Y, ORIGIN_Z + dz)
}
fn pond() -> BlockPos {
    at(2, 0)
}
fn nursery() -> BlockPos {
    at(6, 0)
}
fn greenhouse() -> BlockPos {
    at(9, 0)
}
fn manager() -> BlockPos {
    at(2, 5)
}

/// 农区跨区块边界，必须等目标区块加载后再放，否则写入会被丢掉。
fn put(game: &mut VoxelGame, pos: BlockPos, name: &str) -> Result<(), String> {
    let id = game
        .registry()
        .lookup(name)
        .ok_or(format!("缺少方块 {name}"))?;
    crate::ctx::put(game, pos, id)
}

/// 搭建、下命令并推进到鱼塘和苗圃各完成一次。
pub fn build(game: &mut VoxelGame) -> Result<ZoneReport, String> {
    let mut report = ZoneReport {
        id: "farm".into(),
        center: [ORIGIN_X + 5, PLACE_Y, ORIGIN_Z + 4],
        title: "鱼塘、苗圃、温室与农场管理器".into(),
        lines: Vec::new(),
    };
    goto(game, pond())?;
    // 鱼塘正下方 3×3 是水。
    for dx in -1..=1 {
        for dz in -1..=1 {
            let below = BlockPos::new(pond().x + dx, PLACE_Y - 1, pond().z + dz);
            put(game, below, "base:water")?;
        }
    }
    // 管理器向东、向南各连 4 块边框，内场 3×3。
    for i in 1..=4 {
        put(game, at(2 + i, 5), "base:farm_frame")?;
        put(game, at(2, 5 + i), "base:farm_frame")?;
    }
    for (pos, name) in [
        (pond(), "base:fish_pond_t1"),
        (nursery(), "base:nursery_t2"),
        (greenhouse(), "base:greenhouse_t3"),
        (manager(), "base:farm_manager_t2"),
    ] {
        put(game, pos, name)?;
    }
    settle(game, 5);
    // 等站点读完周围的方块。
    advance_ms(game, 11_000);
    for (target, pos, op, args) in [
        (DEVICES, pond(), "feed", "1"),
        (DEVICES, nursery(), "water", "1"),
        (
            DEVICES,
            nursery(),
            "load",
            "base:sapling base:sapling_maple",
        ),
        (GREENHOUSES, greenhouse(), "supply", "4 1000"),
        (GREENHOUSES, greenhouse(), "choose", "base:crop_wheat"),
        (GREENHOUSES, greenhouse(), "plant", ""),
        (MANAGERS, manager(), "module", "add crop"),
        (MANAGERS, manager(), "zone", "0 base:crop_wheat"),
        (MANAGERS, manager(), "supply", "9 1000"),
    ] {
        if let Err(e) = game.site_command(target, op, pos, args) {
            report
                .lines
                .push(format!("FAIL 农区命令 {target} {op} {args}：{e}"));
        }
    }
    advance_ms(game, 370_000);
    report.lines.extend(verify(game, ""));
    Ok(report)
}

/// 页面上可取出的某种物品件数。
fn takeable(game: &VoxelGame, pos: BlockPos, item: &str) -> u64 {
    game.site_page_at(pos)
        .into_iter()
        .flat_map(|p| p.actions)
        .filter_map(|a| parse_take(&a.key).map(|(i, n)| (i.to_owned(), u64::from(n))))
        .filter(|(i, _)| i == item)
        .map(|(_, n)| n)
        .sum()
}

/// 核对四座机器的产出，读档后再调一次同样成立。
pub fn verify(game: &mut VoxelGame, prefix: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let mut check = |name: &str, ok: bool, got: String| {
        let mark = if ok { "ok" } else { "FAIL" };
        lines.push(format!("{prefix}{mark} {name} {got}"));
    };
    for (name, pos, item, low, high) in [
        ("鱼塘", pond(), "fish_raw", 1, 1),
        ("苗圃", nursery(), "sapling", 1, 1),
        ("农场管理器", manager(), "produce_wheat", 9, u64::MAX),
    ] {
        let _ = goto(game, pos);
        settle(game, 5);
        let n = takeable(game, pos, item);
        check(name, (low..=high).contains(&n), format!("{item} {n}"));
    }
    let _ = goto(game, greenhouse());
    settle(game, 5);
    let harvest = game.site_page_at(greenhouse()).and_then(|p| {
        p.rows
            .into_iter()
            .find(|(k, _)| k == "farm_outputs")
            .map(|(_, v)| v)
    });
    let full = matches!(harvest, Some(SiteValue::Text(_)));
    check("温室收获仓", full, format!("{harvest:?}"));
    lines
}
