//! 库网分区：盘架、线路和终端联网，盘里存着物品。终端要在线、盘要读得出来，
//! 存档重读后依然如此。旁边接一条能直接下单的小产线，见 `vault/orders.rs`。

mod orders;

use crate::ctx::{goto, put, revive, settle};
use crate::ZoneReport;
use mw_play::{disk_for, VoxelGame};
use mw_world::{BlockPos, BlockRegistry};

/// 盘架位置，线路和终端依次在它东侧。
pub const AT: BlockPos = BlockPos {
    x: 280,
    y: 65,
    z: 0,
};
const SLOT: usize = 3;
const COUNT: u64 = 321;
const ITEM: &str = "vault_disk_1";
const DISK: &str = "vault_disk_2";

fn term() -> BlockPos {
    BlockPos::new(AT.x + 2, AT.y, AT.z)
}

/// 搭盘架、线路、终端并放入一张盘。
pub fn build(game: &mut VoxelGame) -> Result<ZoneReport, String> {
    let mut report = ZoneReport {
        id: "vault".into(),
        center: [AT.x, AT.y, AT.z],
        title: "库网终端：存取物品，点“制作”下单".into(),
        lines: Vec::new(),
    };
    revive(game);
    goto(game, AT)?;
    for (dx, name) in [
        (0, "base:vault_rack"),
        (1, "base:vault_line_light"),
        (2, "base:vault_term"),
    ] {
        let id = game
            .registry()
            .lookup(name)
            .ok_or(format!("缺少方块 {name}"))?;
        put(game, BlockPos::new(AT.x + dx, AT.y, AT.z), id)?;
    }
    settle(game, 5);
    let item = game.items().id(ITEM).ok_or("缺少库网物品")?.0;
    let mut disk = disk_for(DISK).ok_or("缺少库网盘")?;
    disk.insert(item, COUNT);
    let Some(vault) = game.vault() else {
        return Err("库网未装配".into());
    };
    vault
        .racks()
        .insert(AT, SLOT, disk)
        .map_err(|e| format!("放盘失败：{e:?}"))?;
    report.lines.push(check(game, ""));
    orders::build(game)?;
    report.lines.push(orders::check(game, ""));
    Ok(report)
}

/// 终端在线且盘内物品数正确为通过。
pub fn check(game: &mut VoxelGame, label: &str) -> String {
    let item = game.items().id(ITEM).map_or(0, |i| i.0);
    let Some(vault) = game.vault() else {
        return format!("FAIL {label}库网未装配");
    };
    let online = vault.verdict(term()).is_some_and(|v| v.online());
    let count = vault.racks().disk(AT, SLOT).map_or(0, |d| d.count(item));
    if online && count == COUNT {
        format!("ok {label}终端在线，盘内物品 {count}")
    } else {
        format!("FAIL {label}终端在线={online}，盘内物品 {count}（应为 {COUNT}）")
    }
}

/// 读档后复查。
pub fn verify(game: &mut VoxelGame) -> Result<String, String> {
    goto(game, AT)?;
    settle(game, 60);
    let first = check(game, "读档后：");
    let second = orders::check(game, "读档后：");
    Ok(if second.starts_with("ok") {
        first
    } else {
        second
    })
}
