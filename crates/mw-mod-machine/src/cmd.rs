//! 加工机器命令解析。先完成全部语法与数值校验，再修改运行时状态。

use mw_world::BlockPos;
use std::str::FromStr;

pub(crate) enum MachineCmd {
    Power(u64),
    PlaceMachine {
        pos: BlockPos,
        tier: u8,
        slots: usize,
        cap: u32,
    },
    RemoveMachine(BlockPos),
    Insert {
        pos: BlockPos,
        item: u32,
        count: u32,
    },
    Order {
        pos: BlockPos,
        recipe_id: u32,
        batches: u64,
    },
    Cancel(BlockPos),
    PlaceFurnace {
        pos: BlockPos,
        heat_power: u64,
        stations: usize,
        temp_deg: u32,
        duration_ms: u64,
        power: u64,
    },
    FurnaceBricks {
        pos: BlockPos,
        count: u32,
    },
    FurnaceOrder {
        pos: BlockPos,
        batches: u64,
        target_deg: u32,
    },
    PlaceRack {
        pos: BlockPos,
        slots: usize,
        cool_ms: u64,
    },
    RackPut {
        pos: BlockPos,
        count: u32,
    },
    RackTake(BlockPos),
}

fn next_num<T: FromStr>(
    parts: &mut std::str::SplitAsciiWhitespace<'_>,
    name: &str,
) -> Result<T, String> {
    parts
        .next()
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| format!("参数 {name} 缺失或非法"))
}

pub(crate) fn check_pos(pos: BlockPos) -> Result<BlockPos, String> {
    if !mw_world::in_horizontal_bounds(i64::from(pos.x), i64::from(pos.z)) {
        return Err("设备坐标越界".into());
    }
    Ok(pos)
}

fn next_pos(parts: &mut std::str::SplitAsciiWhitespace<'_>) -> Result<BlockPos, String> {
    check_pos(BlockPos::new(
        next_num(parts, "x")?,
        next_num(parts, "y")?,
        next_num(parts, "z")?,
    ))
}

fn finish(parts: &mut std::str::SplitAsciiWhitespace<'_>) -> Result<(), String> {
    if parts.next().is_some() {
        return Err("命令包含多余参数".into());
    }
    Ok(())
}

pub(crate) fn parse_cmd(payload: &[u8]) -> Result<MachineCmd, String> {
    let text = std::str::from_utf8(payload).map_err(|_| "加工命令须为 UTF-8")?;
    let mut parts = text.split_ascii_whitespace();
    let op = parts.next().ok_or("加工命令不能为空")?;
    let cmd = match op {
        "power" => MachineCmd::Power(next_num(&mut parts, "watts")?),
        "place_machine" => {
            let pos = next_pos(&mut parts)?;
            let tier: u8 = next_num(&mut parts, "tier")?;
            let slots: usize = next_num(&mut parts, "slots")?;
            let cap: u32 = next_num(&mut parts, "cap")?;
            if tier > 7 || slots == 0 || cap == 0 {
                return Err("机器等级、工位数或容量非法".into());
            }
            MachineCmd::PlaceMachine {
                pos,
                tier,
                slots,
                cap,
            }
        }
        "remove_machine" => MachineCmd::RemoveMachine(next_pos(&mut parts)?),
        "insert" => MachineCmd::Insert {
            pos: next_pos(&mut parts)?,
            item: next_num(&mut parts, "item_id")?,
            count: next_num(&mut parts, "count")?,
        },
        "order" => {
            let pos = next_pos(&mut parts)?;
            let recipe_id = next_num(&mut parts, "recipe_id")?;
            let batches: u64 = next_num(&mut parts, "batches")?;
            if batches == 0 {
                return Err("订单批次数必须大于零".into());
            }
            MachineCmd::Order {
                pos,
                recipe_id,
                batches,
            }
        }
        "cancel" => MachineCmd::Cancel(next_pos(&mut parts)?),
        "place_furnace" => {
            let pos = next_pos(&mut parts)?;
            let heat_power = next_num(&mut parts, "heat_power")?;
            let stations: usize = next_num(&mut parts, "stations")?;
            let temp_deg = next_num(&mut parts, "temp_deg")?;
            let duration_ms: u64 = next_num(&mut parts, "duration_ms")?;
            let power = next_num(&mut parts, "power")?;
            if stations == 0 || duration_ms == 0 {
                return Err("熔炉工位与配方耗时必须大于零".into());
            }
            MachineCmd::PlaceFurnace {
                pos,
                heat_power,
                stations,
                temp_deg,
                duration_ms,
                power,
            }
        }
        "furnace_bricks" => MachineCmd::FurnaceBricks {
            pos: next_pos(&mut parts)?,
            count: next_num(&mut parts, "count")?,
        },
        "furnace_order" => MachineCmd::FurnaceOrder {
            pos: next_pos(&mut parts)?,
            batches: next_num(&mut parts, "batches")?,
            target_deg: next_num(&mut parts, "target_deg")?,
        },
        "place_rack" => {
            let pos = next_pos(&mut parts)?;
            let slots: usize = next_num(&mut parts, "slots")?;
            let cool_ms: u64 = next_num(&mut parts, "cool_ms")?;
            if slots == 0 || cool_ms == 0 {
                return Err("冷却架格数与冷却时间必须大于零".into());
            }
            MachineCmd::PlaceRack {
                pos,
                slots,
                cool_ms,
            }
        }
        "rack_put" => MachineCmd::RackPut {
            pos: next_pos(&mut parts)?,
            count: next_num(&mut parts, "count")?,
        },
        "rack_take" => MachineCmd::RackTake(next_pos(&mut parts)?),
        _ => return Err(format!("未知加工命令：{op}")),
    };
    finish(&mut parts)?;
    Ok(cmd)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_world::{from_i64, Coord};

    #[test]
    fn check_pos_uses_unified_horizontal_limit() {
        let edge = from_i64(mw_world::HORIZONTAL_LIMIT).unwrap();
        assert!(check_pos(BlockPos::new(40_000_000, 0, -40_000_000)).is_ok());
        assert!(check_pos(BlockPos::new(edge, 0, -edge)).is_ok());
        assert!(check_pos(BlockPos::new(Coord::MIN, 0, 0)).is_err());
        assert!(check_pos(BlockPos::new(0, 0, Coord::MIN)).is_err());
        assert!(parse_cmd(b"remove_machine 99999999999999 0 0").is_err());
        assert!(parse_cmd(b"remove_machine nan 0 0").is_err());
        assert!(parse_cmd(b"remove_machine inf 0 0").is_err());
    }
}
