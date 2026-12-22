//! 核电站样板的主控室：控制台上看得到两座大堆芯，各有一个停堆按钮；屏墙没有暗着的屏，有几块在亮。

use crate::ctx::{goto, settle};
use crate::nuclear::count_line;
use crate::plants::off;
use mw_play::{parse_station_valve, VoxelGame};
use mw_world::{BlockPos, BlockRegistry};

/// 控制台方块名。
pub(crate) const DESK: &str = "control_console";

/// 信息屏方块名，暗着时没有后缀。
pub(crate) const SCREEN: &str = "info_screen";

/// 站在控制台前读页面：能停下的大堆芯应有 `want` 座；再数屏墙上亮着和变色的屏。
pub(crate) fn check(
    game: &mut VoxelGame,
    desk: BlockPos,
    screens: &[BlockPos],
    want: usize,
    when: &str,
) -> Result<Vec<String>, String> {
    goto(game, off(desk, [0, 1, 0]))?;
    settle(game, 5);
    let page = game.site_page_at(desk).ok_or("控制台没有页面")?;
    let stops = page.actions.iter();
    let stops = stops.filter(|a| parse_station_valve(&a.key).is_some_and(|(_, _, ml)| ml == 0));
    let what = format!("{when}控制台上能停下的大堆芯");
    let stops = count_line(&what, stops.count(), want);
    let look = |p: BlockPos| {
        let id = game.block(p)?;
        Some(game.registry().def(id)?.name.clone())
    };
    let looks: Vec<String> = screens.iter().filter_map(|&p| look(p)).collect();
    let on = |suffix: &str| looks.iter().filter(|n| n.ends_with(suffix)).count();
    let (lit, still) = (on("_lit"), on("_ready"));
    let what = format!("{when}屏墙上显示着设备的屏（{lit} 块在运转）");
    // 至少有设备在转，否则屏墙说明不了什么。
    let shown = if lit > 0 { lit + still } else { 0 };
    Ok(vec![stops, count_line(&what, shown, screens.len())])
}
