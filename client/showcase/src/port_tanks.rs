//! 多方块口机器的罐：往入罐灌料、读出罐毫升数。

use crate::plants::off;
use mw_play::VoxelGame;
use mw_world::BlockPos;

/// 往 `d` 处口机器的第一个入罐灌 `ml` 毫升流体；罐里已有料装不下时算补过料。
pub(crate) fn pour(
    game: &mut VoxelGame,
    o: BlockPos,
    d: [i32; 3],
    fluid: &str,
    ml: u32,
) -> Result<(), String> {
    let ind = game.industry().ok_or("工业未装配")?;
    let id = ind
        .shop
        .fluid_id(fluid)
        .ok_or(format!("缺少流体 {fluid}"))?;
    ind.with_machine(off(o, d), |mach| {
        mach.tanks_in[0]
            .write()
            .ok()
            .and_then(|mut t| (t.fill(id, ml).is_ok() || t.contents().is_some()).then_some(()))
    })
    .flatten()
    .map(drop)
    .ok_or(format!("{d:?} 处灌不进 {fluid}"))
}

/// 口机器出罐里的流体毫升数。
pub(crate) fn out_tank(game: &mut VoxelGame, o: BlockPos, d: [i32; 3]) -> u64 {
    let Some(ind) = game.industry() else {
        return 0;
    };
    ind.read_machine(off(o, d), |mach| {
        mach.tanks_out[0]
            .read()
            .ok()
            .and_then(|t| t.contents().map(|(_, n)| u64::from(n)))
    })
    .flatten()
    .unwrap_or(0)
}
