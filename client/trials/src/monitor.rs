//! 看监控屏的场景：一个围着牲畜的院子装着一只探头，出生点前面两面屏墙，一面看院子，一面看自己。

use crate::scenes::{at, fill, id, stand};
use mw_play::{VoxelGame, ANIMAL_DAIRY_KIND, ANIMAL_FOWL_KIND};
use mw_runtime::Residency;
use mw_showcase::ctx::{put, settle};
use mw_world::{BlockId, BlockPos};

/// 方块状态里的朝向序号：北 0、东 1、南 2、西 3。
const EAST: u32 = 1;
const SOUTH: u32 = 2;
/// 监控屏站点系统的标识。
const SCREEN_SYSTEM: &str = "base:monitor";

/// 放一块朝向 `facing` 的方块。同一族的朝向变体编号相连。
fn faced(game: &mut VoxelGame, pos: BlockPos, name: &str, facing: u32) -> Result<(), String> {
    let block = BlockId(id(game, name)?.0 + facing);
    put(game, pos, block)
}

/// 院子：围墙里养几头牲畜，西墙上的探头朝东看进去。
fn pen(game: &mut VoxelGame) -> Result<(), String> {
    fill(game, 8..=16, 1..=5, -12..=-2, "cobble")?;
    fill(game, 9..=15, 1..=5, -11..=-3, "air")?;
    // 南墙开一道矮窗，走过去能直接对照画面。
    fill(game, 10..=14, 2..=3, -2..=-2, "glass")?;
    for (kind, x, z) in [
        (ANIMAL_DAIRY_KIND, 12, -8),
        (ANIMAL_DAIRY_KIND, 13, -5),
        (ANIMAL_FOWL_KIND, 11, -7),
        (ANIMAL_FOWL_KIND, 14, -7),
    ] {
        let p = at(x, 1, z);
        let feet = [p.x * 1_000 + 500, p.y * 1_000, p.z * 1_000 + 500];
        game.spawn_actor_kind(kind, feet, Some(Residency::Persistent))
            .ok_or_else(|| format!("放不出 {kind}"))?;
    }
    Ok(())
}

pub(crate) fn build(game: &mut VoxelGame) -> Result<(), String> {
    stand(game, 0, 0)?;
    pen(game)?;
    // 屏前铺一块水泥地，免得高草挡住屏。
    fill(game, -4..=4, 0..=0, -6..=1, "concrete")?;
    // 院子探头嵌在西墙里：背后贴线缆，线缆顺墙外下到电源。
    fill(game, 7..=7, 4..=4, -7..=-7, "cable_t4")?;
    fill(game, 7..=7, 1..=3, -7..=-7, "cable_t4")?;
    fill(game, 7..=7, 1..=1, -6..=-6, "creative_source")?;
    faced(game, at(8, 4, -7), "camera_probe", EAST)?;
    // 屏墙背后的探头：回头看出生点。
    fill(game, 0..=0, 1..=3, -7..=-7, "cable_t4")?;
    fill(game, 0..=0, 1..=1, -8..=-8, "creative_source")?;
    faced(game, at(0, 3, -6), "camera_probe", SOUTH)?;
    // 两面屏墙，中间隔一列；各点一块，其余的跟着它。
    for (xs, clicked, camera) in [(-3..=-1, -2, at(8, 4, -7)), (1..=3, 2, at(0, 3, -6))] {
        for x in xs {
            for y in 1..=2 {
                faced(game, at(x, y, -6), "monitor_screen", SOUTH)?;
            }
        }
        settle(game, 10);
        let spec = format!("{} {} {}", camera.x, camera.y, camera.z);
        game.site_command(SCREEN_SYSTEM, "bind", at(clicked, 1, -6), &spec)?;
    }
    stand(game, 0, 0)?;
    settle(game, 30);
    Ok(())
}
