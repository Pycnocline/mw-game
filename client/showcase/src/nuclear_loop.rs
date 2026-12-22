//! 核电站样板的蒸汽回路：堆芯出汽、汽轮机用汽，冷凝水回到堆芯旁的水罐再进堆芯。
//!
//! 管道的路线在方块数据里，这里只管让每条管朝对的方向流（起点和下一格写在
//! `data/nuclear_plant_pipes.txt`，与方块数据由同一个脚本生成），以及开工前给水罐装水。

use crate::ctx::{advance_ms, goto, settle, wait_loaded};
use crate::plants::off;
use mw_play::VoxelGame;
use mw_world::BlockPos;

const DATA: &str = include_str!("../data/nuclear_plant_pipes.txt");
/// 水罐相对堆芯控制器的位置（堆芯朝北）。
const TANK: [i32; 3] = [0, 0, 8];
/// 每个水罐装的水。一成蒸汽不回水，每秒约少 19 毫升，这些够用三个多小时，比燃料棒的两小时长。
const WATER_ML: u32 = 240_000;

/// 一条管：是不是蒸汽管、起点格与它的下一格，相对厂区中心。
type Pipe = (bool, [i32; 3], [i32; 3]);

fn pipes() -> Result<Vec<Pipe>, String> {
    DATA.lines()
        .map(|line| {
            let mut parts = line.split(' ');
            let kind = parts.next();
            let n: Vec<i32> = parts.filter_map(|v| v.parse().ok()).collect();
            match (kind, n.as_slice()) {
                (Some(kind @ ("steam" | "water")), &[a, b, c, x, y, z]) => {
                    Ok((kind == "steam", [a, b, c], [x, y, z]))
                }
                _ => Err(format!("核电站管道数据有坏行：{line}")),
            }
        })
        .collect()
}

/// 蒸汽管的条数，也就是由堆芯供汽的汽轮机台数。
pub(crate) fn fed() -> Result<usize, String> {
    Ok(pipes()?.iter().filter(|p| p.0).count())
}

/// 给每条管定方向，给每座堆芯的水罐装水。返回出错的说明。
pub(crate) fn start(
    game: &mut VoxelGame,
    center: BlockPos,
    cores: &[BlockPos],
) -> Result<Vec<String>, String> {
    let mut bad = Vec::new();
    for (_, from, next) in pipes()? {
        let from = off(center, from);
        goto(game, from)?;
        settle(game, 2);
        if !game.set_arrow(from, off(center, next)) {
            bad.push(format!("FAIL 管道 {from:?} 定不了方向"));
        }
    }
    let water = game
        .industry()
        .and_then(|i| i.shop.fluid_id("water"))
        .ok_or("缺少流体 water")?;
    for &core in cores {
        goto(game, core)?;
        settle(game, 2);
        let filled = game.tank_at(off(core, TANK)).is_some_and(|t| {
            t.write()
                .is_ok_and(|mut t| t.fill(water, WATER_ML).is_ok_and(|n| n > 0))
        });
        if !filled {
            bad.push(format!("FAIL 堆芯 {core:?} 旁的水罐装不进水"));
        }
    }
    Ok(bad)
}

/// 依次站到两座反应堆大楼前，等那半边的管道整条载入，再推进 `ms` 毫秒。
///
/// 管道只在整条都载入时才流：走远了有一段卸载，那条管就停，回来再接着流。核对用的加载范围
/// 装不下整个厂区，所以两半边分开走。
pub(crate) fn run_both_halves(
    game: &mut VoxelGame,
    center: BlockPos,
    ms: u64,
) -> Result<(), String> {
    for side in [-36, 36] {
        let stand = off(center, [side, 1, -14]);
        goto(game, stand)?;
        for x in (-26..=26).step_by(8) {
            for z in (-26..=26).step_by(8) {
                wait_loaded(game, off(stand, [x, 0, z]))?;
            }
        }
        settle(game, 5);
        advance_ms(game, ms);
    }
    Ok(())
}
