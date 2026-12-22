//! 核电站样板的余热利用：右边机组把冷水烧成温水，沿管道送进南墙外的四座温室。
//!
//! 冷水罐和别的大水罐一起装水；这里给温室播种，核对温水真的到了、作物种下了。

use crate::ctx::{goto, settle};
use crate::nuclear::{count_line, CENTER};
use crate::nuclear_loop;
use mw_play::{SiteValue, VoxelGame};
use mw_world::BlockPos;

/// 温室控制器的方块名。
pub(crate) const HOUSE: &str = "greenhouse_t4";
/// 样板里有几座，数据改动后对不上就说明造型脚本漏摆了。
const HOUSES: usize = 4;
const TARGET: &str = "base:greenhouses";
/// 每座种几株。四座种满也用不完一台机组的温水，这里种一半看得出收成就行。
const PLANTS: usize = 16;
/// 管道灌满、温水流到温室要的时间，留了余量。
const TRIP_MS: u64 = 20_000;
/// 站在机组和温室中间，整条温水管都载入才流。
const STAND: [i32; 3] = [36, 1, 40];

/// 补给并播种。返回出错的说明。
pub(crate) fn start(game: &mut VoxelGame, houses: &[BlockPos]) -> Result<Vec<String>, String> {
    let mut bad = Vec::new();
    for &at in houses {
        goto(game, at)?;
        settle(game, 2);
        let mut run = |op: &str, args: &str| {
            if let Err(e) = game.site_command(TARGET, op, at, args) {
                bad.push(format!("FAIL 核电站温室 {at:?} {op}：{e}"));
            }
        };
        run("supply", "400 1000000");
        run("choose", "base:crop_wheat");
        for _ in 0..PLANTS {
            run("plant", "");
        }
    }
    Ok(bad)
}

/// 页面上的温水存量（毫升）。
fn warm(game: &VoxelGame, at: BlockPos) -> Option<u32> {
    let page = game.site_page_at(at)?;
    let (_, value) = page.rows.into_iter().find(|(k, _)| k == "farm_warm")?;
    match value {
        SiteValue::Text(v) => v.parse().ok(),
        _ => None,
    }
}

/// 机组转着的时候，四座温室都要收到温水。
pub(crate) fn check(
    game: &mut VoxelGame,
    houses: &[BlockPos],
    when: &str,
) -> Result<Vec<String>, String> {
    nuclear_loop::run_half(game, CENTER, STAND, TRIP_MS)?;
    let mut good = 0;
    for &at in houses {
        goto(game, at)?;
        settle(game, 2);
        good += usize::from(warm(game, at).is_some_and(|ml| ml > 0));
    }
    let what = format!("{when}收到机组温水的温室");
    Ok(vec![count_line(&what, good, HOUSES)])
}
