//! 联柜器分区：一箱煤经管道进联柜器，联柜器只往已装煤的抽屉柜放货，延伸件把范围从 12 格扩到 18 格。
//!
//! 期望值由规则独立推导（延伸 6 格，单格柜每格 2048，联柜器按坐标顺序、只收已装同种物品的柜）：
//! - 近柜距联柜器 5 格，预装 2040 煤，余量 8；
//! - 空柜距 7 格，没装煤，不收；
//! - 远柜距 15 格，只有联柜器贴着延伸件（范围 18）才够得着，预装 1 煤；
//! - 外柜距 20 格，超出范围，预装 1 煤，不收；
//! - 源箱 24 煤：近柜先收 8，余下 16 给远柜，源箱清空。终点：近柜 2048、空柜 0、远柜 17、外柜 1。

use crate::ctx::{advance_ms, goto, put, revive, settle, wait_loaded};
use crate::factory::PLACE_Y;
use crate::ZoneReport;
use mw_play::{ChestStack, VoxelGame};
use mw_world::{BlockPos, BlockRegistry};

const X: i32 = 250;
const Z: i32 = 2600;
const STOCK: u32 = 24;

fn hub() -> BlockPos {
    BlockPos::new(X + 3, PLACE_Y, Z)
}
fn source() -> BlockPos {
    BlockPos::new(X, PLACE_Y, Z)
}
/// (名称, 距离联柜器的格数, 预装煤)。
const CABINETS: [(&str, i32, u32); 4] = [
    ("近柜", 5, 2040),
    ("空柜", 7, 0),
    ("远柜", 15, 1),
    ("外柜", 20, 1),
];
/// 期望终点煤数，顺序同 [`CABINETS`]。
const WANT: [u32; 4] = [2048, 0, 17, 1];

fn cab(dz: i32) -> BlockPos {
    BlockPos::new(X + 3, PLACE_Y, Z + dz)
}

fn block(game: &VoxelGame, name: &str) -> Result<mw_world::BlockId, String> {
    game.registry()
        .lookup(&format!("base:{name}"))
        .ok_or_else(|| format!("缺少方块 {name}"))
}

fn coal(game: &VoxelGame) -> Result<u32, String> {
    game.items().id("coal").map(|i| i.0).ok_or("缺少煤".into())
}

/// 搭建源箱、管道、联柜器、延伸件与四座抽屉柜，推进后核对。
pub fn build(game: &mut VoxelGame) -> Result<ZoneReport, String> {
    let mut report = ZoneReport {
        id: "drawer_hub".into(),
        center: [X + 3, PLACE_Y, Z + 10],
        title: "联柜器只往范围内已装同种物品的抽屉柜放货，延伸件把范围扩到 18 格".into(),
        lines: Vec::new(),
    };
    revive(game);
    goto(game, hub())?;
    for (_, dz, _) in CABINETS {
        wait_loaded(game, cab(dz))?;
    }
    let layout = [
        (source(), "chest"),
        (BlockPos::new(X + 1, PLACE_Y, Z), "pipe_t0"),
        (BlockPos::new(X + 2, PLACE_Y, Z), "pipe_t0"),
        (hub(), "drawer_hub"),
        (BlockPos::new(X + 3, PLACE_Y + 1, Z), "drawer_hub_relay"),
    ];
    for (p, name) in layout {
        let id = block(game, name)?;
        put(game, p, id)?;
    }
    let drawer = block(game, "drawer_1")?;
    let coal = coal(game)?;
    for (_, dz, pre) in CABINETS {
        goto(game, cab(dz))?;
        put(game, cab(dz), drawer)?;
        settle(game, 3);
        if pre > 0 {
            let c = game.chest_at(cab(dz)).ok_or("抽屉柜没有存储")?;
            c.write()
                .map_err(|_| "柜子被占用")?
                .give(ChestStack::new(mw_items::ItemId(coal), pre));
        }
    }
    goto(game, source())?;
    settle(game, 5);
    let c = game.chest_at(source()).ok_or("源头不是箱子")?;
    c.write()
        .map_err(|_| "箱子被占用")?
        .give(ChestStack::new(mw_items::ItemId(coal), STOCK));
    advance_ms(game, 600_000);
    report.lines.extend(verify(game, "")?);
    Ok(report)
}

/// 核对四座柜与源箱的煤数。
pub fn verify(game: &mut VoxelGame, prefix: &str) -> Result<Vec<String>, String> {
    let coal = coal(game)?;
    let mut out = Vec::new();
    for ((name, dz, _), want) in CABINETS.into_iter().zip(WANT) {
        goto(game, cab(dz))?;
        let got = game
            .chest_at(cab(dz))
            .and_then(|c| c.read().ok().map(|c| c.count_of(coal)));
        out.push(if got == Some(want) {
            format!("{prefix}ok 联柜器 {name} 距 {dz} 格 煤 {want}")
        } else {
            format!("{prefix}FAIL 联柜器 {name} 距 {dz} 格 煤应为 {want}，实际 {got:?}")
        });
    }
    goto(game, source())?;
    let left = game
        .chest_at(source())
        .and_then(|c| c.read().ok().map(|c| c.count_of(coal)));
    out.push(if left == Some(0) {
        format!("{prefix}ok 联柜器源箱清空")
    } else {
        format!("{prefix}FAIL 联柜器源箱应清空，剩 {left:?}")
    });
    Ok(out)
}
