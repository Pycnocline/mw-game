//! 抽屉柜分区：单格柜与装了一个加深件的双格柜，核对每格容量、一种物品只占一格，读档后仍在。
//!
//! 期望值由规则独立推导：单格柜每格 2048；双格柜基础每格 1024，装一个加深件后每格 2048。
//! 单格柜塞 5000 煤只收 2048；双格柜塞 3000 煤和 3000 铁粉各收 2048（各占一格），再塞 1 煤收 0。
//! 联柜器的范围与延伸件由单元测试核对，这里不接管线。

use crate::ctx::{goto, put, settle};
use crate::factory::PLACE_Y;
use crate::ZoneReport;
use mw_play::{ChestStack, VoxelGame};
use mw_world::{BlockPos, BlockRegistry};

const ORIGIN_X: i32 = 250;
/// 与蜂场区（z=2000 起）错开。
const ORIGIN_Z: i32 = 2400;

fn single() -> BlockPos {
    BlockPos::new(ORIGIN_X + 2, PLACE_Y, ORIGIN_Z)
}
fn double() -> BlockPos {
    BlockPos::new(ORIGIN_X + 4, PLACE_Y, ORIGIN_Z)
}

fn item(game: &VoxelGame, key: &str) -> Result<u32, String> {
    game.items()
        .id(key)
        .map(|i| i.0)
        .ok_or_else(|| format!("缺少物品 {key}"))
}

/// 搭建两座柜并塞货。
pub fn build(game: &mut VoxelGame) -> Result<ZoneReport, String> {
    let mut report = ZoneReport {
        id: "drawers".into(),
        center: [ORIGIN_X + 3, PLACE_Y, ORIGIN_Z],
        title: "单格抽屉柜（每格 2048）与装了加深件的双格柜（每格 2048，一种物品只占一格）".into(),
        lines: Vec::new(),
    };
    let (coal, dust) = (item(game, "coal")?, item(game, "iron_dust")?);
    for (pos, name) in [(single(), "base:drawer_1"), (double(), "base:drawer_2")] {
        goto(game, pos)?;
        let id = game
            .registry()
            .lookup(name)
            .ok_or_else(|| format!("缺少方块 {name}"))?;
        put(game, pos, id)?;
        settle(game, 5);
    }
    if !game.install_depth_kit(double()) {
        report.lines.push("FAIL 双格柜装不上加深件".into());
    }
    let mut give = |pos: BlockPos, item: u32, n: u32| {
        game.chest_at(pos).map(|c| {
            c.write().map_or(0, |mut c| {
                c.give(ChestStack::new(mw_items::ItemId(item), n))
            })
        })
    };
    for (name, pos, item, n, want) in [
        ("单格柜", single(), coal, 5000, 2048),
        ("双格柜", double(), coal, 3000, 2048),
        ("双格柜", double(), dust, 3000, 2048),
        ("双格柜同种再放", double(), coal, 1, 0),
    ] {
        let got = give(pos, item, n);
        report.lines.push(if got == Some(want) {
            format!("ok {name} 放入 {n} 实收 {want}")
        } else {
            format!("FAIL {name} 放入 {n} 应收 {want}，实收 {got:?}")
        });
    }
    Ok(report)
}

/// 读档后核对库存与容量还在。
pub fn verify(game: &mut VoxelGame, prefix: &str) -> Result<Vec<String>, String> {
    let (coal, dust) = (item(game, "coal")?, item(game, "iron_dust")?);
    let mut lines = Vec::new();
    for (name, pos, item, want, cap) in [
        ("单格柜", single(), coal, 2048, 2048),
        ("双格柜", double(), coal, 2048, 2048),
        ("双格柜", double(), dust, 2048, 2048),
    ] {
        goto(game, pos)?;
        settle(game, 5);
        let got = game
            .chest_at(pos)
            .and_then(|c| c.read().ok().map(|c| (c.count_of(item), c.slot_cap())));
        lines.push(if got == Some((want, Some(cap))) {
            format!("{prefix}ok {name} 物品 {item} 存 {want}，每格容量 {cap}")
        } else {
            format!("{prefix}FAIL {name} 物品 {item} 应存 {want}、容量 {cap}，实际 {got:?}")
        });
    }
    Ok(lines)
}
