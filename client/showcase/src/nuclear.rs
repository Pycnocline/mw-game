//! 核电站样板厂区：约十二万格、能走进去的整座厂区，两座池式大堆芯各带一套整机汽轮机组，
//! 另有八座裂变堆芯和十二台小汽轮机。
//!
//! 造型在 `data/nuclear_plant.txt`，由 `tools/gen_nuclear_plant.py` 生成，不要手改。每行是一段
//! 沿 x 的连续格：`y z 起点 长度 方块`，偏移相对 [`CENTER`]。冷却塔和开关站目前只是外形。
//! 大堆芯与大机组见 `nuclear_grand`，燃料厂房见 `nuclear_fuel`，干式贮存场见 `nuclear_store`。
//! 八座小堆芯各用自己多余的热给一台小汽轮机供汽（见 `nuclear_loop`），
//! 另外四台备用，用完灌进去的蒸汽就停。

use crate::ctx::{advance_ms, goto, put, revive, settle};
use crate::nuclear_grand::Grand;
use crate::nuclear_loop;
use crate::plants::{block, buffered, drain, off};
use crate::port_tanks::pour;
use crate::ZoneReport;
use mw_play::VoxelGame;
use mw_world::{BlockId, BlockPos, AIR};
use std::collections::BTreeMap;

const DATA: &str = include_str!("../data/nuclear_plant.txt");
/// 厂区中央的地面格：在出生点正北，南大门朝着出生点。
pub const CENTER: BlockPos = BlockPos {
    x: 0,
    y: 64,
    z: -200,
};

const CORE: &str = "fission_core_controller_t3";
const TURBINE: &str = "turbine_controller_t3";
/// 样板里堆芯与汽轮机的数量，数据改动后对不上就说明造型脚本漏摆了。
const CORES: usize = 8;
const TURBINES: usize = 12;
/// 堆芯朝北摆，汽轮机朝南摆，下面的偏移都相对控制器、按摆好的朝向写。
const CORE_POWER: [([i32; 3], &str); 2] = [
    ([-3, 0, 3], "port_energy_t3"),
    ([3, 0, 3], "port_energy_t3"),
];
const TURBINE_POWER: [([i32; 3], &str); 2] = [
    ([-1, 0, -3], "port_energy_t3"),
    ([1, 0, -3], "port_energy_t3"),
];
const STEAM_IN: [i32; 3] = [0, 0, -5];
const STEAM_ML: u32 = 1_500;
/// 开工后走多久再查：蒸汽要先走完最长的一条管。
const WARM_MS: u64 = 15_000;
/// 读档后查一座大堆芯之前，先在它那半边走这么久。厂区不在加载范围里时蒸汽送不走，大堆芯降到零待命，
/// 池水里最多攒下满功率 53 秒的热，放到 12 秒以下才升功率，满流量下约 41 秒。
const RESTART_MS: u64 = 60_000;
/// 一个区块的边长：逐区块走过去再放，免得写进没载入的区块。
const CHUNK: i32 = 16;

/// 按区块归好的方块。
type Chunks = BTreeMap<[i32; 3], Vec<(BlockPos, BlockId)>>;

fn row(line: &str) -> Option<([i32; 4], &str)> {
    let mut parts = line.split(' ');
    let mut number = || parts.next()?.parse().ok();
    let head = [number()?, number()?, number()?, number()?];
    Some((head, parts.next()?))
}

/// 数据里的全部方块，和各种控制器的位置。
#[derive(Default)]
struct Plan {
    chunks: Chunks,
    cores: Vec<BlockPos>,
    turbines: Vec<BlockPos>,
    grand: Grand,
}

fn plan(game: &VoxelGame) -> Result<Plan, String> {
    let mut plan = Plan::default();
    let mut ids = BTreeMap::from([("air", AIR)]);
    for line in DATA.lines() {
        let ([y, z, x, len], name) = row(line).ok_or(format!("核电站数据有坏行：{line}"))?;
        let id = match ids.get(name) {
            Some(id) => *id,
            None => *ids.entry(name).or_insert(block(game, name)?),
        };
        for x in x..x + len {
            let at = off(CENTER, [x, y, z]);
            let key = [at.x, at.y, at.z].map(|v| v.div_euclid(CHUNK));
            plan.chunks.entry(key).or_default().push((at, id));
            match name {
                CORE => plan.cores.push(at),
                TURBINE => plan.turbines.push(at),
                _ => plan.grand.note(name, at),
            }
        }
    }
    Ok(plan)
}

/// 这台汽轮机有没有堆芯供汽：进汽口外面是不是接着管道。
fn piped(game: &VoxelGame, at: BlockPos) -> Result<bool, String> {
    let [x, y, z] = STEAM_IN;
    Ok(game.block(off(at, [x, y, z - 1])) == Some(block(game, "fluid_pipe_t3")?))
}

/// 给一台汽轮机装铁叶轮；备用的那几台再灌一些蒸汽。
fn feed(game: &mut VoxelGame, at: BlockPos) -> Result<(), String> {
    let ind = game.industry().ok_or("工业未装配")?;
    let rotor = ind
        .items()
        .id("turbine_rotor_iron")
        .ok_or("缺少物品 turbine_rotor_iron")?
        .0;
    ind.with_machine(at, |mach| mach.input.insert(rotor, 1))
        .ok_or("汽轮机控制器不是机器")?;
    if piped(game, at)? {
        return Ok(());
    }
    pour(game, at, STEAM_IN, "steam", STEAM_ML)
}

/// 每座设备的发电缓冲（毫单位）：先堆芯后汽轮机。
fn readings(game: &mut VoxelGame, cores: &[BlockPos], turbines: &[BlockPos]) -> Vec<u64> {
    let mut out: Vec<u64> = cores
        .iter()
        .map(|&at| buffered(game, at, &CORE_POWER))
        .collect();
    out.extend(
        turbines
            .iter()
            .map(|&at| buffered(game, at, &TURBINE_POWER)),
    );
    out
}

pub(crate) fn count_line(what: &str, good: usize, all: usize) -> String {
    let mark = if good == all && all > 0 { "ok" } else { "FAIL" };
    format!("{mark} {what} {good}/{all}")
}

/// 逐座走到跟前看控制器有没有换上运转外观：厂区比加载范围大，不能站在一处看全部。
fn lit(game: &mut VoxelGame, what: &str, cores: &[BlockPos]) -> Result<String, String> {
    let mut good = 0;
    for &at in cores {
        goto(game, at)?;
        settle(game, 2);
        let lines = crate::looks::check(game, &[("", at)]);
        good += usize::from(lines.iter().all(|l| l.starts_with("ok")));
    }
    Ok(count_line(what, good, cores.len()))
}

/// 铺好整座厂区，灌汽后推进游戏时间。
pub fn build(game: &mut VoxelGame) -> Result<ZoneReport, String> {
    let Plan {
        chunks,
        cores,
        turbines,
        grand,
    } = plan(game)?;
    let cells: usize = chunks.values().map(Vec::len).sum();
    let mut report = ZoneReport {
        id: "nuclear".into(),
        center: [CENTER.x, CENTER.y + 1, CENTER.z + 82],
        title: format!("核电站样板厂区，{cells} 格，坐标在南大门外；两座发蓝光的大堆芯水池各推动一套五十四格长的汽轮机组，电存进旁边的储能阵列；两座大楼之间是燃料厂房，退下来的燃料棒经管道进乏燃料水池，凉透后再送到南门外的干式贮存场，余热还能发一点电；右边机组的余热把冷水烧成温水，送进南墙外的四座温室；另有八座小堆芯和十二台小汽轮机"),
        lines: vec![
            count_line("数据里的堆芯", cores.len(), CORES),
            count_line("数据里的汽轮机", turbines.len(), TURBINES),
            count_line("数据里的蒸汽管", nuclear_loop::fed("steam")?, CORES),
        ],
    };
    for ([cx, cy, cz], blocks) in &chunks {
        revive(game);
        let middle = BlockPos::new(cx * CHUNK + 8, cy * CHUNK + 8, cz * CHUNK + 8);
        if game.block(middle).is_none() {
            goto(game, middle)?;
        }
        for &(at, id) in blocks {
            put(game, at, id)?;
        }
    }
    settle(game, 5);
    for &at in cores.iter().chain(&turbines) {
        goto(game, at)?;
        settle(game, 2);
    }
    // 结构成形与口开容量发生在第一次推进里，灌料前先走一小段。
    advance_ms(game, 200);
    for &at in &turbines {
        goto(game, at)?;
        if let Err(e) = feed(game, at) {
            report.lines.push(format!("FAIL {e}"));
        }
    }
    report
        .lines
        .extend(nuclear_loop::start(game, CENTER, &cores)?);
    report.lines.extend(grand.counts()?);
    report.lines.extend(grand.start(game)?);
    report.lines.push(grand.halls(game, "")?);
    for stand in [nuclear_loop::SMALL, nuclear_loop::BIG] {
        nuclear_loop::run_both_halves(game, CENTER, stand, WARM_MS)?;
    }
    let now = readings(game, &cores, &turbines);
    let (atom, steam) = now.split_at(cores.len());
    let live = |v: &[u64]| v.iter().filter(|n| **n > 0).count();
    report.lines.extend([
        count_line("在发电的堆芯", live(atom), cores.len()),
        count_line("在发电的汽轮机", live(steam), turbines.len()),
    ]);
    report.lines.push(lit(game, "亮起运转外观的堆芯", &cores)?);
    report.lines.extend(grand.check(game, "", 0)?);
    Ok(report)
}

/// 读档后堆芯要还在运转，存下的电要还在；汽轮机再灌一次蒸汽要能接着发。
pub fn verify(game: &mut VoxelGame) -> Result<Vec<String>, String> {
    let Plan {
        cores,
        turbines,
        grand,
        ..
    } = plan(game)?;
    for &at in cores.iter().chain(&turbines) {
        goto(game, at)?;
        settle(game, 2);
    }
    advance_ms(game, 200);
    let before = readings(game, &cores, &turbines);
    let mut lines = vec![grand.halls(game, "读档后")?];
    for &at in &turbines {
        // 走远后载全的管道还会接着送汽，存盘前可能已经发满。
        drain(game, at, &TURBINE_POWER);
        if let Err(e) = feed(game, at) {
            lines.push(format!("FAIL 读档后{e}"));
        }
    }
    for (stand, ms) in [(nuclear_loop::SMALL, WARM_MS), (nuclear_loop::BIG, WARM_MS)] {
        nuclear_loop::run_both_halves(game, CENTER, stand, ms)?;
    }
    let after = readings(game, &cores, &turbines);
    // 堆芯的缓冲可能早已充满，满了不再增加，只要存下的电没丢。
    let kept = (0..cores.len()).filter(|&i| after[i] > 0 && after[i] >= before[i]);
    let more = (cores.len()..after.len()).filter(|&i| before[i] > 0 && after[i] > 0);
    lines.extend([
        count_line("读档后还有电的堆芯", kept.count(), cores.len()),
        count_line("读档后继续发电的汽轮机", more.count(), turbines.len()),
    ]);
    lines.push(lit(game, "读档后亮起运转外观的堆芯", &cores)?);
    lines.extend(grand.check(game, "读档后", RESTART_MS)?);
    // 只在读档后、汽轮机读数之后查：查这一项要多走半分钟，放在存盘前会把小汽轮机的缓冲充满，
    // 读档后就看不出它们还在发电。
    lines.extend(grand.fuel(game, "读档后")?);
    Ok(lines)
}
