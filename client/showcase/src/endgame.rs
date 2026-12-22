//! 终局分区：一台微粒收集器接五档电源（等离子涡轮控制器烧热等离子），持续产出星际微粒。
//!
//! 期望值由规则独立推导：收集器每份需要 300 秒（一格方块一个单元），所以供电充足时
//! 310 秒至少出 1 份。展示世界里别的分区也在推进游戏时间，产出只会更多，因此这里只核对
//! “有产出”与“读档后取空缓冲仍有新产出”。精确的账目（450 秒 1 份、900 秒 3 份、断电不走）在
//! `mw-factory-host` 的集成测试里手算。

use crate::ctx::{advance_ms, goto, settle};
use crate::factory::{source_blocks, stock, Cell, PLACE_Y};
use crate::ZoneReport;
use mw_play::VoxelGame;
use mw_world::{BlockPos, BlockRegistry};

const ORIGIN_X: i32 = 250;
/// 与蜂场（z=2000 起）错开。
const ORIGIN_Z: i32 = 3000;
const STATION: &str = "particle_collector";
const ITEM: &str = "stellar_particle";
/// 一份的耗时再加一点余量，毫秒。
const ONE_PARTICLE_MS: u64 = 310_000;

fn collector() -> BlockPos {
    BlockPos::new(ORIGIN_X + 2, PLACE_Y, ORIGIN_Z)
}

fn cell() -> Cell {
    Cell {
        station: STATION.into(),
        recipes: Vec::new(),
    }
}

fn count(game: &mut VoxelGame) -> Option<u32> {
    let ind = game.industry()?;
    let id = ind.items().id(ITEM)?.0;
    ind.read_machine(collector(), |m| m.output.count(id))
}

/// 搭建电源、电缆与收集器，供电推进一份的时间。
pub fn build(game: &mut VoxelGame) -> Result<ZoneReport, String> {
    let at = collector();
    let mut report = ZoneReport {
        id: "endgame".into(),
        center: [at.x, at.y, at.z],
        title: "微粒收集器（五档电源，每 300 秒一份星际微粒）".into(),
        lines: Vec::new(),
    };
    goto(game, at)?;
    let (gen_name, cable_name) = source_blocks(5);
    let ids = [
        (BlockPos::new(ORIGIN_X, PLACE_Y, ORIGIN_Z), gen_name),
        (BlockPos::new(ORIGIN_X + 1, PLACE_Y, ORIGIN_Z), cable_name),
        (at, "particle_collector"),
    ]
    .map(|(p, n)| (p, n, game.registry().lookup(&format!("base:{n}"))));
    for (p, n, id) in ids {
        let Some(id) = id else {
            report.lines.push(format!("FAIL 缺少方块 {n}"));
            return Ok(report);
        };
        game.set_block(p, id);
    }
    settle(game, 5);
    let Some(ind) = game.industry() else {
        return Err("工业未装配".into());
    };
    if !ind.is_machine(at) {
        report
            .lines
            .push("FAIL 收集器放下后不是机器，机器壳映射没生效".into());
        return Ok(report);
    }
    stock(ind, &cell(), at);
    advance_ms(game, ONE_PARTICLE_MS);
    report.lines.push(line(count(game), 1, ""));
    Ok(report)
}

fn line(got: Option<u32>, at_least: u32, prefix: &str) -> String {
    let at = collector();
    match got {
        Some(n) if n >= at_least => format!(
            "{prefix}ok {STATION} @{},{},{} {ITEM} {n}（至少 {at_least}）",
            at.x, at.y, at.z
        ),
        _ => format!("{prefix}FAIL {STATION} {ITEM} 应至少 {at_least}，实际 {got:?}"),
    }
}

/// 读档后核对：产出还在，补足燃料后再供电一份的时间，产出继续增加。
pub fn verify(game: &mut VoxelGame) -> Result<Vec<String>, String> {
    let at = collector();
    goto(game, at)?;
    settle(game, 5);
    let before = count(game).unwrap_or(0);
    let mut lines = vec![line(Some(before), 1, "读档后保留：")];
    if let Some(ind) = game.industry() {
        stock(ind, &cell(), at);
        // 别的分区推进很久时缓冲会堆满 64 而停产，先取空再看有没有新出的。
        if let Some(item) = ind.items().id(ITEM) {
            ind.with_machine(at, |mach| mach.output.extract(item.0, u32::MAX));
        }
    }
    advance_ms(game, ONE_PARTICLE_MS);
    lines.push(line(count(game), 1, "读档后继续："));
    Ok(lines)
}
