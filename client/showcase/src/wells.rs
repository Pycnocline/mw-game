//! 流体田分区：找到一块水田，在上面搭“发电机 - 线缆 - 抽水机”，抽水机真的在出水。
//!
//! 田的位置只由种子决定，所以分区坐标要搜索得到，写进分区说明里。

use crate::ctx::{advance_ms, goto, revive, settle};
use crate::ZoneReport;
use mw_fluidfield::FieldMap;
use mw_play::VoxelGame;
use mw_world::{BlockPos, BlockRegistry};
use mw_worldgen::LatticeFields;

const Y: i32 = 65;
const COAL_STEP: u32 = 64;
/// 向东找田的起点和步长。
const FROM_X: i32 = 170;
const STEP: i32 = 6;
const LIMIT_X: i32 = 30_000;

/// 在 z=0 线上找一处三格宽都是同一块水田的位置。
pub fn find_water(seed: i64) -> Option<i32> {
    let map = LatticeFields::new(seed);
    let id = |x: i32| map.field_at(i64::from(x), 0).map(|f| (f.id, f.fluid));
    (FROM_X..LIMIT_X).step_by(STEP as usize).find(|&x| {
        let here = id(x);
        here.as_ref().is_some_and(|f| f.1 == "water") && (-1..=1).all(|d| id(x + d) == here)
    })
}

fn pumped(game: &mut VoxelGame, pump: BlockPos) -> u32 {
    game.industry()
        .and_then(|ind| ind.with_machine(pump, |m| m.tanks_out[0].read().unwrap().amount()))
        .unwrap_or(0)
}

/// 搭抽水站并推进时间，核对出水。返回抽水机位置供读档后复查。
pub fn build(game: &mut VoxelGame, seed: i64) -> Result<(ZoneReport, Option<BlockPos>), String> {
    let mut report = ZoneReport {
        id: "wells".into(),
        center: [0, Y, 0],
        title: "水田上的抽水站，持续出水".into(),
        lines: Vec::new(),
    };
    let Some(x) = find_water(seed) else {
        report.lines.push("FAIL 找不到水田".into());
        return Ok((report, None));
    };
    report.center = [x, Y, 0];
    let pump = BlockPos::new(x, Y, 0);
    revive(game);
    goto(game, pump)?;
    let at = |dx: i32| BlockPos::new(x + dx, Y - 1, 0);
    let named = |g: &VoxelGame, n: &str| g.registry().lookup(n).ok_or(format!("缺少方块 {n}"));
    let (gen, cable, pump_block) = (
        named(game, "base:generator")?,
        named(game, "base:cable")?,
        named(game, "base:water_pump_t1")?,
    );
    game.set_block(at(-1), gen);
    game.set_block(at(0), cable);
    game.set_block(at(1), cable);
    game.set_block(pump, pump_block);
    settle(game, 5);
    if let Some(ind) = game.industry() {
        for _ in 0..8 {
            if ind.add_fuel(at(-1), "coal", COAL_STEP) == 0 {
                break;
            }
        }
    }
    advance_ms(game, 60_000);
    let n = pumped(game, pump);
    report.lines.push(if n > 0 {
        format!("ok 抽水机 @{x},{Y},0 已抽出 {n} 毫升")
    } else {
        format!("FAIL 抽水机 @{x},{Y},0 没有出水")
    });
    Ok((report, Some(pump)))
}

/// 读档后再推进，水量要继续增加（先取走旧水腾出罐位）。
pub fn verify(game: &mut VoxelGame, pump: BlockPos) -> Result<String, String> {
    goto(game, pump)?;
    settle(game, 30);
    let kept = pumped(game, pump);
    if let Some(ind) = game.industry() {
        let gen = BlockPos::new(pump.x - 1, pump.y - 1, pump.z);
        for _ in 0..8 {
            if ind.add_fuel(gen, "coal", COAL_STEP) == 0 {
                break;
            }
        }
        ind.with_machine(pump, |m| {
            let mut t = m.tanks_out[0].write().unwrap();
            let a = t.amount();
            t.drain(a);
        });
    }
    advance_ms(game, 30_000);
    let now = pumped(game, pump);
    Ok(if kept > 0 && now > 0 {
        format!("ok 读档后保留 {kept} 毫升，清空后 30 秒又抽出 {now}")
    } else {
        format!("FAIL 读档后抽水机不工作（保留 {kept}，再抽 {now}）")
    })
}
