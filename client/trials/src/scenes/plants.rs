//! 工厂类场景：单座样板厂房和整座厂区，进场时都在生产。

use super::{at, GROUND};
use glam::Vec3;
use mw_play::VoxelGame;
use mw_showcase::ctx::{goto, settle};
use mw_world::BlockPos;

/// 展示世界的炼化厂房，备好料正在出塑料。进场飞在两排设备之间的走道上。
pub(crate) fn refinery(game: &mut VoxelGame) -> Result<(), String> {
    let mut halls = mw_showcase::running_hall::ALL.iter();
    let sample = halls.find(|s| s.id == "refinery-hall");
    let sample = sample.ok_or("没有炼化厂房样板")?;
    let report = sample.build(game)?;
    if report.failed() {
        return Err(report.lines.join("\n"));
    }
    let aisle = sample.origin.offset([3, 6, 11]);
    mw_showcase::ctx::revive(game);
    goto(game, aisle)?;
    settle(game, 5);
    Ok(())
}

/// 电池厂房样板，备好料正在出电池包。进场站在过道西头朝东看。
pub(crate) fn battery(game: &mut VoxelGame) -> Result<(), String> {
    running_hall(game, "battery-hall", [4, 1, 12])
}

/// 铝厂房样板，备好料正在出铝板铝杆。进场站在北过道西头朝东看。
pub(crate) fn alum(game: &mut VoxelGame) -> Result<(), String> {
    running_hall(game, "alum-hall", [2, 1, 12])
}

/// 展示世界的汽车厂，备好料正在出整车。进场站在停车场东边的出车道上，朝西北看得到厂房和卷帘门。
pub(crate) fn car(game: &mut VoxelGame) -> Result<(), String> {
    running_hall(game, "car-hall", [86, 1, 60])
}

/// 整座汽车厂区：五栋车间互相供料，正在出整车。进场站在停车场北边的路上，面朝总装车间的玻璃南墙。
pub(crate) fn car_campus(game: &mut VoxelGame) -> Result<(), String> {
    campus(game, "car", [-10, 50])
}

/// 造船厂区：厂房正在出整船。进场站在厂房南边的路上，朝东南看得到船坞的龙门吊和码头。
pub(crate) fn ship_campus(game: &mut VoxelGame) -> Result<(), String> {
    campus(game, "ship", [6, 12])
}

/// 港口：两座码头隔水相望，货轮正装着箱子开回来。进场站在岸桥西边的码头上，朝东南看得到水面和岸桥。
pub(crate) fn port(game: &mut VoxelGame) -> Result<(), String> {
    campus(game, "port", [-44, 12])
}

/// 净水厂区：站在厂前路上，前面是玻璃墙的净水厂房，身后是露天水池。
pub(crate) fn water(game: &mut VoxelGame) -> Result<(), String> {
    campus(game, "water", [26, 1])
}

/// 光伏厂区：站在厂前路上，前面是玻璃墙的光伏厂房，身后是地面电站。
pub(crate) fn solar(game: &mut VoxelGame) -> Result<(), String> {
    campus(game, "solar", [26, 1])
}

/// 搭好一整座厂区并开工，让玩家站到地面上的 `x`、`z`。
fn campus(game: &mut VoxelGame, slug: &str, [x, z]: [i32; 2]) -> Result<(), String> {
    mw_showcase::campus::raise(game, slug)?;
    mw_showcase::ctx::revive(game);
    goto(game, at(x, 1, z))?;
    let feet = Vec3::new(x as f32 + 0.5, GROUND as f32 + 1.05, z as f32 + 0.5);
    game.teleport(feet);
    settle(game, 5);
    Ok(())
}

/// 搭好一座会运转的样板厂房，让玩家站到 `spot`（相对厂房西北下角）。
pub(crate) fn running_hall(game: &mut VoxelGame, id: &str, spot: [i32; 3]) -> Result<(), String> {
    let hall = mw_showcase::running_hall::ALL
        .into_iter()
        .find(|s| s.id == id)
        .ok_or(format!("缺少样板厂房 {id}"))?;
    let report = hall.build(game)?;
    if report.failed() {
        return Err(report.lines.join("\n"));
    }
    let o = hall.origin;
    let stand_at = BlockPos::new(o.x + spot[0], o.y + spot[1], o.z + spot[2]);
    mw_showcase::ctx::revive(game);
    goto(game, stand_at)?;
    game.teleport(Vec3::new(
        stand_at.x as f32 + 0.5,
        stand_at.y as f32 + 0.05,
        stand_at.z as f32 + 0.5,
    ));
    settle(game, 5);
    Ok(())
}
