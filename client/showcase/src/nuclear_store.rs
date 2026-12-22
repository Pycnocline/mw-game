//! 核电站样板的干式贮存场：水池凉透的燃料棒沿管道过来，余热发的电充进旁边两台电池。
//!
//! 池里第一批燃料要两个多小时才凉透，等不起，所以开工时先往贮存场放半场，读档后再从水池的出料口送一件，
//! 看它是不是真的沿管道过来了。

use crate::ctx::{advance_ms, goto, settle};
use crate::nuclear::count_line;
use crate::plants::off;
use mw_play::VoxelGame;
use mw_world::BlockPos;

/// 贮存场控制器的方块名。
pub(crate) const STORE: &str = "dry_store_controller_t6";
/// 收料口与两台电池，相对控制器。
const COOLED: [i32; 3] = [-4, 0, 0];
const BATTERIES: [[i32; 3]; 2] = [[-2, 0, 10], [2, 0, 10]];
/// 一件组件的根数。
const ASSEMBLY: u32 = 9;
/// 先放进来的件数。
const STOCK: u32 = 32;
/// 一件走完管道的时间，留了余量。
const TRIP_MS: u64 = 30_000;

fn cooled(game: &mut VoxelGame) -> Result<u32, String> {
    let ind = game.industry().ok_or("工业未装配")?;
    let id = ind.items().id("fission_rod_cooled").map(|i| i.0);
    id.ok_or("缺少物品 fission_rod_cooled".into())
}

/// 放半场燃料。返回出错的说明。
pub(crate) fn start(game: &mut VoxelGame, store: BlockPos) -> Result<Vec<String>, String> {
    goto(game, store)?;
    settle(game, 2);
    let (rod, want) = (cooled(game)?, STOCK * ASSEMBLY);
    let ind = game.industry().ok_or("工业未装配")?;
    let put = ind.with_machine(off(store, COOLED), |m| m.input.insert(rod, want));
    Ok(match put == Some(want) {
        true => Vec::new(),
        false => vec![format!("FAIL 干式贮存场只收下 {put:?} 根燃料棒")],
    })
}

/// 一台电池里存了多少（毫单位）。
fn stored(game: &mut VoxelGame, at: BlockPos) -> Option<u64> {
    let view = game.industry()?.shop.factory.storage_view(at)?;
    Some(view.stored)
}

/// 从水池的出料口送一件过来，看它走完管道、被贮存场收下；再看两台电池有电、控制器亮着。
pub(crate) fn check(
    game: &mut VoxelGame,
    store: BlockPos,
    outlet: BlockPos,
    when: &str,
) -> Result<Vec<String>, String> {
    // 站在水池和贮存场中间，整条管道都载入才走得动。
    goto(game, off(store, [0, 1, -9]))?;
    settle(game, 5);
    let rod = cooled(game)?;
    let ind = game.industry().ok_or("工业未装配")?;
    let sent = ind.with_machine(outlet, |m| m.output.insert(rod, ASSEMBLY));
    advance_ms(game, TRIP_MS);
    let ind = game.industry().ok_or("工业未装配")?;
    let left = ind.with_machine(outlet, |m| m.output.count(rod));
    let waiting = ind.with_machine(off(store, COOLED), |m| m.input.count(rod));
    let charged = BATTERIES
        .iter()
        .filter(|&&d| stored(game, off(store, d)).is_some_and(|mu| mu > 0))
        .count();
    let lit = crate::looks::check(game, &[("", store)]);
    let good = [
        sent == Some(ASSEMBLY) && left == Some(0),
        waiting == Some(0),
        lit.iter().all(|l| l.starts_with("ok")),
    ];
    Ok(vec![
        count_line(
            &format!("{when}干式贮存场沿管道收到燃料棒、收空料口、亮起运转外观"),
            good.iter().filter(|b| **b).count(),
            good.len(),
        ),
        count_line(
            &format!("{when}靠余热充上电的电池"),
            charged,
            BATTERIES.len(),
        ),
    ])
}
