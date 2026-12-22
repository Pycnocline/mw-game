//! 核电站样板的燃料厂房：两座大堆芯退下来的燃料棒经物料管送进同一口乏燃料水池。
//!
//! 大堆芯烧完第一批要四个多小时，等不起，所以开工时先往池里放半池燃料，读档后再往两个退料口各放一件，
//! 看它们是不是真的沿管道进了池。

use crate::ctx::{advance_ms, goto, settle, wait_loaded};
use crate::nuclear::count_line;
use crate::plants::off;
use mw_play::VoxelGame;
use mw_world::BlockPos;

/// 水池控制器的方块名。
pub(crate) const BASIN: &str = "fuel_basin_controller_t6";
/// 收料口与水罐，相对控制器，下同。
const HOT: [i32; 3] = [-6, 0, 5];
/// 冷却燃料棒的出料口。
pub(crate) const COOLED: [i32; 3] = [6, 0, 5];
const TANK: [i32; 3] = [2, 0, 12];
/// 一件组件的根数。
const ASSEMBLY: u32 = 9;
/// 先放进池里的件数：一座满功率大堆芯常年占的格数。
const STOCK: u32 = 32;
/// 料口里的一件走完四十几格物料管的时间，留了余量。
const TRIP_MS: u64 = 15_000;

/// 站到水池与退料口中间，等那条物料管沿途都载入：核对用的加载范围够不到左右两头。
fn stand(game: &mut VoxelGame, basin: BlockPos, outlet: BlockPos) -> Result<(), String> {
    let side = (outlet.x - basin.x).signum();
    goto(game, off(basin, [side * 16, 1, 5]))?;
    for x in (-8..=40).step_by(8) {
        for z in [basin.z, outlet.z] {
            wait_loaded(game, BlockPos::new(basin.x + side * x, basin.y, z))?;
        }
    }
    settle(game, 5);
    Ok(())
}

fn spent(game: &mut VoxelGame) -> Result<u32, String> {
    let ind = game.industry().ok_or("工业未装配")?;
    let id = ind.items().id("fission_rod_spent").map(|i| i.0);
    id.ok_or("缺少物品 fission_rod_spent".into())
}

/// 放半池燃料（水罐和大堆芯的一起装水）。返回出错的说明。
pub(crate) fn start(game: &mut VoxelGame, basin: BlockPos) -> Result<Vec<String>, String> {
    let mut bad = Vec::new();
    goto(game, basin)?;
    settle(game, 2);
    let (rod, want) = (spent(game)?, STOCK * ASSEMBLY);
    let ind = game.industry().ok_or("工业未装配")?;
    let put = ind.with_machine(off(basin, HOT), |m| m.input.insert(rod, want));
    if put != Some(want) {
        bad.push(format!("FAIL 乏燃料水池只收下 {put:?} 根燃料棒"));
    }
    Ok(bad)
}

/// 从一个退料口送一件过去（要先站好），返回退料口是不是空了。
fn send(game: &mut VoxelGame, outlet: BlockPos) -> Result<bool, String> {
    let rod = spent(game)?;
    let ind = game.industry().ok_or("工业未装配")?;
    let put = ind.with_machine(outlet, |m| m.output.insert(rod, ASSEMBLY));
    if put != Some(ASSEMBLY) {
        return Ok(false);
    }
    advance_ms(game, TRIP_MS);
    let ind = game.industry().ok_or("工业未装配")?;
    Ok(ind.with_machine(outlet, |m| m.output.count(rod)) == Some(0))
}

/// 往每个退料口放一件，看它们沿物料管走掉、池子全收下了；再看池子在耗水、在运转。
pub(crate) fn check(
    game: &mut VoxelGame,
    basin: BlockPos,
    outlets: &[BlockPos],
    when: &str,
) -> Result<Vec<String>, String> {
    let rod = spent(game)?;
    let (mut gone, mut thirsty) = (0, true);
    for &outlet in outlets {
        stand(game, basin, outlet)?;
        let before = water(game, basin);
        gone += usize::from(send(game, outlet)?);
        thirsty &= before.zip(water(game, basin)).is_some_and(|(a, b)| b < a);
    }
    let ind = game.industry().ok_or("工业未装配")?;
    let left = ind.with_machine(off(basin, HOT), |m| m.input.count(rod));
    let lit = crate::looks::check(game, &[("", basin)]);
    let lit = lit.iter().all(|l| l.starts_with("ok"));
    let good = [left == Some(0), thirsty, lit];
    Ok(vec![
        count_line(
            &format!("{when}沿物料管送走乏燃料的退料口"),
            gone,
            outlets.len(),
        ),
        count_line(
            &format!("{when}乏燃料水池收空了料口、在耗水、亮起运转外观"),
            good.iter().filter(|b| **b).count(),
            good.len(),
        ),
    ])
}

/// 水罐里还有多少毫升。
fn water(game: &mut VoxelGame, basin: BlockPos) -> Option<u32> {
    let tank = game.tank_at(off(basin, TANK))?;
    let amount = tank.read().ok()?.amount();
    Some(amount)
}
