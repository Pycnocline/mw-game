//! 窑炉分区：控制器、三圈耐火砖外壁和电力端口组成的多方块窑体，连上发电机后加热、出料，
//! 旁边的冷却架同时计时。窑体要成形、有产出、存档重读后继续跑才算通过。

use crate::ctx::{advance_ms, goto, put, revive, settle, wait_loaded};
use crate::ZoneReport;
use mw_play::VoxelGame;
use mw_runtime::RawCmd;
use mw_world::{BlockPos, BlockRegistry};

/// 每次下的订单数：一张订单出一批料，多下几张让窑持续开工。
const ORDERS: usize = 30;

/// 窑炉区的控制器位置。窑体外壁向两侧各伸一格，z 取 0 让外壁跨 z=-1 的相邻区块，
/// 同时检验跨区块的多方块读档后仍成形。
pub const AT: BlockPos = BlockPos {
    x: 250,
    y: 65,
    z: 0,
};

fn command(
    g: &VoxelGame,
    op: u64,
    p: BlockPos,
    verb: &str,
    params: &str,
) -> Result<RawCmd, String> {
    let target = if verb == "fuel" {
        "base:block_power"
    } else {
        "base:machine"
    };
    Ok(RawCmd {
        player: 1,
        op,
        expected_revision: g.production_revision(target).ok_or("缺少生产模块")?,
        target: target.into(),
        payload: format!("{verb} {} {} {} {params}", p.x, p.y, p.z).into_bytes(),
    })
}

fn at(dx: i32) -> BlockPos {
    BlockPos::new(AT.x + dx, AT.y, AT.z)
}

/// 搭窑体并开火。
pub fn build(game: &mut VoxelGame) -> Result<ZoneReport, String> {
    let mut report = ZoneReport {
        id: "kiln".into(),
        center: [AT.x, AT.y, AT.z],
        title: "窑体加发电机和冷却架，已开火下单".into(),
        lines: Vec::new(),
    };
    revive(game);
    goto(game, AT)?;
    for (dx, key) in [
        (-3, "generator"),
        (-2, "cable"),
        (-1, "kiln_port"),
        (0, "kiln_ctrl"),
        (5, "cooling_rack"),
    ] {
        let id = game
            .registry()
            .lookup(&format!("base:{key}"))
            .ok_or(format!("缺少方块 {key}"))?;
        put(game, at(dx), id)?;
    }
    let brick = game
        .registry()
        .lookup("base:kiln_brick")
        .ok_or("缺少方块 kiln_brick")?;
    for d in mw_play::kiln_bricks() {
        put(game, at(0).offset(d), brick)?;
    }
    settle(game, 5);
    let mut op = 0;
    for (target, verb, params) in [
        (-3, "fuel", "base:coal 64"),
        (0, "furnace_bricks", "1"),
        (5, "rack_put", "3"),
    ]
    .into_iter()
    .chain((0..ORDERS).map(|_| (0, "furnace_order", "1 500")))
    {
        op += 1;
        let cmd = command(game, op, at(target), verb, params)?;
        if let Err(e) = game.production_command(cmd) {
            report.lines.push(format!("FAIL 命令 {verb} 被拒绝：{e:?}"));
        }
    }
    advance_ms(game, 30_000);
    report.lines.push(check(game, ""));
    report
        .lines
        .extend(crate::looks::check_formed(game, &[("窑控制器", AT)]));
    Ok(report)
}

/// 窑体成形且已出料为通过。
pub fn check(game: &mut VoxelGame, label: &str) -> String {
    let s = game.production_snapshot();
    let delivered = s
        .furnaces
        .iter()
        .find(|f| f.pos == AT)
        .map_or(0, |f| f.delivered);
    if s.structures.formed >= 1 && delivered > 0 {
        format!("ok {label}窑体已成形，累计出料 {delivered} 批")
    } else {
        format!(
            "FAIL {label}窑体 成形={} 出料={delivered}",
            s.structures.formed
        )
    }
}

/// 读档后再推进，出料数要继续增加。
pub fn verify(game: &mut VoxelGame) -> Result<String, String> {
    goto(game, AT)?;
    // 窑体跨 z=-1 的相邻区块：读档后那一块比控制器所在区块晚流入，成形要等它到齐。
    for d in mw_play::kiln_bricks() {
        wait_loaded(game, AT.offset(d))?;
    }
    settle(game, 30);
    let before = game
        .production_snapshot()
        .furnaces
        .iter()
        .find(|f| f.pos == AT)
        .map_or(0, |f| f.delivered);
    let cmd = command(game, 100, at(-3), "fuel", "base:coal 64")?;
    let _ = game.production_command(cmd);
    let cmd = command(game, 100 + ORDERS as u64 + 1, at(0), "furnace_bricks", "1")?;
    let _ = game.production_command(cmd);
    for i in 0..ORDERS {
        let cmd = command(game, 101 + i as u64, at(0), "furnace_order", "1 500")?;
        let _ = game.production_command(cmd);
    }
    advance_ms(game, 30_000);
    let now = game
        .production_snapshot()
        .furnaces
        .iter()
        .find(|f| f.pos == AT)
        .map_or(0, |f| f.delivered);
    Ok(if now > before {
        format!("ok 读档后：出料 {before} → {now} 批")
    } else {
        let snap = game.production_snapshot();
        let f = snap.furnaces.iter().find(|f| f.pos == AT);
        format!(
            "FAIL 读档后：出料没有增加（{before} → {now}）成形={} 炉={:?}",
            snap.structures.formed,
            f.map(|f| (f.temp_deg, f.bricks, f.energy_used))
        )
    })
}
