//! 基因实验室分区：一座终端，接通手动供电、开营养液、入库培养原料。
//!
//! 期望值按操作独立推出：没有菌种也没有订单，入库的 40 份水和 10 份培养基原样留着。
//! 按钮与读数走站点页（[`VoxelGame::site_press`]、[`VoxelGame::site_page_at`]），和玩家右键看到的一致。

use crate::ctx::{goto, settle};
use crate::factory::PLACE_Y;
use crate::ZoneReport;
use mw_play::{SiteValue, VoxelGame, LAB_TERMINAL_BLOCK};
use mw_world::{BlockPos, BlockRegistry};

const ORIGIN_X: i32 = 250;
/// 与魔法分区（z=4000 起）错开。
const ORIGIN_Z: i32 = 5000;

fn terminal() -> BlockPos {
    BlockPos::new(ORIGIN_X + 2, PLACE_Y, ORIGIN_Z)
}

/// 搭建并下命令。
pub fn build(game: &mut VoxelGame) -> Result<ZoneReport, String> {
    let mut report = ZoneReport {
        id: "lab".into(),
        center: [ORIGIN_X + 2, PLACE_Y, ORIGIN_Z],
        title: "基因实验室终端：右键看状态，供电、营养液按钮".into(),
        lines: Vec::new(),
    };
    let pos = terminal();
    goto(game, pos)?;
    let Some(id) = game.registry().lookup(LAB_TERMINAL_BLOCK) else {
        report
            .lines
            .push(format!("FAIL 缺少方块 {LAB_TERMINAL_BLOCK}"));
        return Ok(report);
    };
    game.set_block(pos, id);
    settle(game, 5);
    let Some(page) = game.site_page_at(pos) else {
        report.lines.push("FAIL 终端没有站点页".into());
        return Ok(report);
    };
    for action in page
        .actions
        .iter()
        .filter(|a| a.key == "power_on" || a.key == "nutrient_on")
    {
        game.site_press(pos, action)?;
    }
    if let Some(target) = page.actions.first().map(|a| a.target.clone()) {
        for args in ["water 40", "culture_medium 10"] {
            game.site_command(&target, "stock", pos, args)?;
        }
    }
    report.lines.extend(verify(game, ""));
    Ok(report)
}

/// 核对终端页的库存行，读档后再调一次同样成立。
pub fn verify(game: &mut VoxelGame, prefix: &str) -> Vec<String> {
    let pos = terminal();
    let _ = goto(game, pos);
    settle(game, 5);
    let stock = game.site_page_at(pos).and_then(|p| {
        p.rows
            .into_iter()
            .find(|(k, _)| k == "stock")
            .map(|(_, v)| v)
    });
    let ok = matches!(&stock, Some(SiteValue::Text(t))
        if t.contains("water ×40") && t.contains("culture_medium ×10"));
    vec![if ok {
        format!(
            "{prefix}ok 基因实验室终端 @{},{},{} 库存 水 40、培养基 10",
            pos.x, pos.y, pos.z
        )
    } else {
        format!("{prefix}FAIL 基因实验室终端库存不对：{stock:?}")
    }]
}
