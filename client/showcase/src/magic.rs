//! 魔法分区：存储终端、注谐台、仪式祭台、熬釜、药草蒸馏器各一座，全部经站点宿主托管；
//! 团队研究与谐质装备两行见 [`crate::magic_team`]，
//! 谐质存储网络见 [`crate::magic_net`]。
//!
//! 搭建时下命令并推进 30 秒，读档后再逐座核对结果；核对会取走产物，所以只在读档后调用一次。
//! 期望值由规则独立推导（站点命令的返回值就是实收或实出量）：
//! - 存储终端：1 级元件容量 1000，存刚 600、预留 100，取 600 只给自由量 500；
//! - 注谐台（1 级每秒 5 谐）：灌刚 20、要刚 8，第 2 秒到齐，30 秒内必然完成；
//! - 祭台：旁边摆 4 朵花、9 块树叶，评分 3×4 + min(9,6)×2 = 24，每秒回复 24；扫到植物后
//!   几秒就攒够启动成本 100，启动记第 1 次；
//! - 熬釜：基料速作，延时 ×2，增强 +1，出药 `base:potion_swift 2 1 0 1`；
//! - 蒸馏器：2 束药草 100 毫升水通电 8 秒出 1 份药草精，30 秒内必然完成并搬进出货盘。

use crate::ctx::{advance_ms, goto, settle};
use crate::factory::PLACE_Y;
use crate::ZoneReport;
use mw_play::VoxelGame;
use mw_world::{BlockPos, BlockRegistry};

const ORIGIN_X: i32 = 252;
/// 与终局分区（z=3000 起）错开，五座沿 z 排开，都在同一个区块列里。
const ORIGIN_Z: i32 = 4000;
const STORE: (&str, &str) = ("base:essence_terminal", "base:essence_store");
const TABLE: (&str, &str) = ("base:infusion_table_t1", "base:infusion_table");
const ALTAR: (&str, &str) = ("base:ritual_altar", "base:ritual_altar_site");
const BREW: (&str, &str) = ("base:brew_cauldron", "base:brew_cauldron_site");
const STILL: (&str, &str) = ("base:herb_distillery", "base:herb_distillery_site");
/// 搭建后推进的游戏毫秒。
const RUN_MS: u64 = 30_000;

fn at(i: i32) -> BlockPos {
    BlockPos::new(ORIGIN_X, PLACE_Y, ORIGIN_Z + 3 * i)
}

fn cmd(
    game: &mut VoxelGame,
    site: (&str, &str),
    i: i32,
    op: &str,
    args: &str,
) -> Result<Vec<u8>, String> {
    game.site_command(site.1, op, at(i), args)
        .map_err(|e| format!("{} 命令 {op} {args}：{e}", site.0))
}

fn le(out: Vec<u8>) -> Option<u32> {
    Some(u32::from_le_bytes(out.try_into().ok()?))
}

/// 搭建五座设备、下命令并推进 30 秒。
pub fn build(game: &mut VoxelGame) -> Result<ZoneReport, String> {
    let mut report = ZoneReport {
        id: "magic".into(),
        center: [ORIGIN_X, PLACE_Y, ORIGIN_Z + 6],
        title: "魔法：存储终端、注谐台、仪式祭台、熬釜、药草蒸馏器各一座，另有谐质存储网络".into(),
        lines: Vec::new(),
    };
    for (i, (block, _)) in [STORE, TABLE, ALTAR, BREW, STILL].into_iter().enumerate() {
        let pos = at(i as i32);
        goto(game, pos)?;
        let Some(id) = game.registry().lookup(block) else {
            report.lines.push(format!("FAIL 缺少方块 {block}"));
            return Ok(report);
        };
        game.set_block(pos, id);
        settle(game, 5);
    }
    // 祭台扫描周围植物回储量：4 朵花、9 块树叶摆在它东侧两排。
    let altar = at(2);
    for n in 0..13 {
        let block = if n < 4 {
            "base:flower_red"
        } else {
            "base:leaves"
        };
        let Some(id) = game.registry().lookup(block) else {
            report.lines.push(format!("FAIL 缺少方块 {block}"));
            return Ok(report);
        };
        let pos = BlockPos::new(altar.x + 2 + n % 3, altar.y, altar.z - 2 + n / 3);
        game.set_block(pos, id);
    }
    settle(game, 5);
    let script: [(_, i32, &str, &str); 12] = [
        (STORE, 0, "insert", "rigid 600"),
        (STORE, 0, "order", "1 rigid 100"),
        (TABLE, 1, "fill", "rigid 20"),
        (TABLE, 1, "start", "rigid 8"),
        (ALTAR, 2, "offer", "base:herb 1"),
        (BREW, 3, "base", "swift"),
        (BREW, 3, "add", "delay"),
        (BREW, 3, "add", "boost"),
        (STILL, 4, "herbs", "2"),
        (STILL, 4, "water", "100"),
        (STILL, 4, "power", "1"),
        (STILL, 4, "start", ""),
    ];
    for (site, i, op, args) in script {
        if let Err(e) = cmd(game, site, i, op, args) {
            report.lines.push(format!("FAIL {e}"));
        }
    }
    report.lines.extend(crate::magic_team::build(game));
    report.lines.extend(crate::magic_net::build(game));
    advance_ms(game, RUN_MS);
    report
        .lines
        .push("ok 已搭建并推进 30 秒，读档后核对产物".into());
    Ok(report)
}

/// 读档后核对五座设备；核对会取走产物，只调用一次。
pub fn verify(game: &mut VoxelGame) -> Result<Vec<String>, String> {
    let mut lines = Vec::new();
    let mut check = |name: &str, got: Result<String, String>, want: &str| {
        lines.push(match got {
            Ok(g) if g == want => format!("读档后：ok {name} {want}"),
            Ok(g) => format!("读档后：FAIL {name} 应为 {want}，实际 {g}"),
            Err(e) => format!("读档后：FAIL {name} {e}"),
        });
    };
    for i in 0..5 {
        goto(game, at(i))?;
        settle(game, 5);
    }
    let num = |r: Result<Vec<u8>, String>| r.map(|o| le(o).map_or("?".into(), |n| n.to_string()));
    let text = |r: Result<Vec<u8>, String>| r.map(|o| String::from_utf8_lossy(&o).into_owned());
    // 存刚 600、预留 100：自由量 500。
    check(
        "存储终端取刚 600",
        num(cmd(game, STORE, 0, "withdraw", "rigid 600")),
        "500",
    );
    // 注谐台要刚 8，30 秒内到齐：收取成功（输出为空文本）。
    check(
        "注谐台收取",
        text(cmd(game, TABLE, 1, "collect", "")).map(|_| "已到齐".into()),
        "已到齐",
    );
    // 祭台每秒回复 24，成本 100：启动成功，记第 1 次。
    check(
        "祭台启动仪式",
        num(cmd(
            game,
            ALTAR,
            2,
            "launch",
            "base:ritual_calm 3 1 100 base:herb 1",
        )),
        "1",
    );
    check(
        "熬釜出药",
        text(cmd(game, BREW, 3, "finish", "")),
        "base:potion_swift 2 1 0 1",
    );
    // 宿主把药草精搬进出货盘：蒸馏器窗口给出取走 1 份的按钮。
    let tray = game.site_page_at(at(4)).and_then(|page| {
        page.actions
            .iter()
            .find_map(|a| mw_play::parse_take(&a.key).map(|(item, n)| format!("{item} {n}")))
    });
    check(
        "蒸馏器出货盘里的药草精",
        tray.ok_or_else(|| "出货盘是空的".into()),
        "herb_extract 1",
    );
    lines.extend(crate::magic_team::verify(game));
    lines.extend(crate::magic_net::verify(game));
    Ok(lines)
}
