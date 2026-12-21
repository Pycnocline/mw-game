//! 装备、背包与照明系统运行时命令解析与执行。

use crate::extra::ToolExtra;
use crate::system::{GearSystem, LampEntry, ToolEvent};
use mw_gear::{Shape, ToolParts, ToolState};
use mw_wear::{set_darkness, Bag, BagTier, Cell, Darkness, Dir, Lamp};

pub(crate) type Parts<'a> = std::str::SplitAsciiWhitespace<'a>;

pub(crate) fn next_num<T: std::str::FromStr>(
    parts: &mut std::str::SplitAsciiWhitespace<'_>,
    name: &str,
) -> Result<T, String> {
    parts
        .next()
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| format!("参数 {name} 缺失或非法"))
}

pub(crate) fn ensure_end(parts: &mut std::str::SplitAsciiWhitespace<'_>) -> Result<(), String> {
    if parts.next().is_some() {
        return Err("命令包含多余参数".into());
    }
    Ok(())
}

fn parse_bag_tier(raw: &str) -> Result<BagTier, String> {
    match raw {
        "cloth" => Ok(BagTier::Cloth),
        "leather" => Ok(BagTier::Leather),
        "reinforced" => Ok(BagTier::Reinforced),
        _ => Err(format!("未知背包等级：{raw}")),
    }
}

fn parse_dir(raw: &str) -> Result<Dir, String> {
    match raw {
        "east" => Ok(Dir::East),
        "west" => Ok(Dir::West),
        "up" => Ok(Dir::Up),
        "down" => Ok(Dir::Down),
        "north" => Ok(Dir::North),
        "south" => Ok(Dir::South),
        _ => Err(format!("未知朝向：{raw}")),
    }
}

fn exec_tool(
    sys: &mut GearSystem,
    op: &str,
    parts: &mut std::str::SplitAsciiWhitespace<'_>,
) -> Result<Vec<u8>, String> {
    match op {
        "tool_craft" => {
            let id: u32 = next_num(parts, "id")?;
            let shape =
                Shape::from_key(parts.next().ok_or("缺少工具形状")?).ok_or("未知工具形状")?;
            let blade = parts.next().ok_or("缺少刃部材料")?.to_string();
            let handle = parts.next().ok_or("缺少握柄材料")?.to_string();
            let binding = parts.next().ok_or("缺少箍件材料")?.to_string();
            ensure_end(parts)?;
            if sys.tools.contains_key(&id) {
                return Err("工具编号已存在".into());
            }
            let tool_parts = ToolParts {
                shape,
                blade,
                handle,
                binding,
            };
            if tool_parts.stats(&sys.table).is_none() {
                return Err("工具部件材料不存在或不可作为握柄".into());
            }
            sys.tools.insert(id, ToolState::new(tool_parts));
            sys.extras.insert(id, ToolExtra::default());
            sys.dirty = true;
            Ok(Vec::new())
        }
        "tool_use" => {
            let id: u32 = next_num(parts, "id")?;
            let wear: u32 = next_num(parts, "wear")?;
            ensure_end(parts)?;
            if wear == 0 {
                return Err("磨损量必须大于 0".into());
            }
            let (stats, traits) = sys.tool_stats(id)?;
            let dur = stats.durability;
            let tool = sys.tools.get_mut(&id).ok_or("指定工具不存在")?;
            // 坚韧：每 4 次耗耐久免扣 1 次；已损坏的工具不再磨损也不计次数。
            let charged = if tool.is_broken(dur) {
                0
            } else {
                sys.extras
                    .entry(id)
                    .or_default()
                    .tough
                    .spend_n(&traits, wear)
            };
            let broken = tool.use_once(dur, charged);
            let remaining = tool.remaining(dur);
            sys.dirty = true;
            sys.queued.push(ToolEvent {
                tool_id: id,
                broken,
                remaining,
            });
            Ok(remaining.to_le_bytes().to_vec())
        }
        "tool_repair" => {
            let id: u32 = next_num(parts, "id")?;
            let units: u32 = next_num(parts, "units")?;
            ensure_end(parts)?;
            if units == 0 {
                return Err("修复材料份数必须大于 0".into());
            }
            let dur = sys.tool_stats(id)?.0.durability;
            let tool = sys.tools.get_mut(&id).ok_or("指定工具不存在")?;
            let rep = tool.repair(dur, units);
            let remaining = tool.remaining(dur);
            let broken = tool.is_broken(dur);
            sys.dirty = true;
            sys.queued.push(ToolEvent {
                tool_id: id,
                broken,
                remaining,
            });
            Ok(rep.restored.to_le_bytes().to_vec())
        }
        _ => unreachable!(),
    }
}

fn exec_bag(
    sys: &mut GearSystem,
    op: &str,
    parts: &mut std::str::SplitAsciiWhitespace<'_>,
) -> Result<Vec<u8>, String> {
    match op {
        "bag_add" => {
            let id: u32 = next_num(parts, "id")?;
            let tier = parse_bag_tier(parts.next().ok_or("缺少背包等级")?)?;
            ensure_end(parts)?;
            if sys.bags.contains_key(&id) {
                return Err("背包编号已存在".into());
            }
            sys.bags.insert(id, Bag::new(tier));
            sys.dirty = true;
            Ok(Vec::new())
        }
        "bag_upgrade" => {
            let id: u32 = next_num(parts, "id")?;
            let to = parse_bag_tier(parts.next().ok_or("缺少目标背包等级")?)?;
            ensure_end(parts)?;
            let bag = sys.bags.get_mut(&id).ok_or("指定背包不存在")?;
            bag.upgrade(to).map_err(|e| e.to_string())?;
            sys.dirty = true;
            Ok(Vec::new())
        }
        "bag_filter" => {
            let id: u32 = next_num(parts, "id")?;
            let csv = parts.next().ok_or("缺少过滤列表")?;
            ensure_end(parts)?;
            let kinds: Vec<String> = if csv == "-" {
                Vec::new()
            } else {
                csv.split(',').map(str::to_string).collect()
            };
            let bag = sys.bags.get_mut(&id).ok_or("指定背包不存在")?;
            bag.set_filter(&kinds).map_err(|e| e.to_string())?;
            sys.dirty = true;
            Ok(Vec::new())
        }
        "bag_absorb" => {
            let id: u32 = next_num(parts, "id")?;
            let item = parts.next().ok_or("缺少物品名称")?;
            let qty: u32 = next_num(parts, "qty")?;
            let stack_max: u32 = next_num(parts, "stack_max")?;
            ensure_end(parts)?;
            if qty == 0 || stack_max == 0 {
                return Err("数量与堆叠上限必须大于 0".into());
            }
            let bag = sys.bags.get_mut(&id).ok_or("指定背包不存在")?;
            if !mw_wear::can_nest(crate::PACKS.contains(&item)) {
                return Err("背包不可嵌套".into());
            }
            let (absorbed, _) = bag.absorb(item, qty, stack_max);
            if absorbed > 0 {
                sys.dirty = true;
            }
            Ok(absorbed.to_le_bytes().to_vec())
        }
        _ => unreachable!(),
    }
}

pub(crate) fn exec_cmd(
    sys: &mut GearSystem,
    now_ms: u64,
    payload: &[u8],
) -> Result<Vec<u8>, String> {
    let text = std::str::from_utf8(payload).map_err(|_| "装备命令须为 UTF-8")?;
    let mut parts = text.split_ascii_whitespace();
    let op = parts.next().ok_or("装备命令不能为空")?;
    if now_ms < sys.now_ms {
        return Err("装备时钟不能回退".into());
    }
    let result = match op {
        "tool_craft" | "tool_use" | "tool_repair" => exec_tool(sys, op, &mut parts),
        "bag_add" | "bag_upgrade" | "bag_filter" | "bag_absorb" => exec_bag(sys, op, &mut parts),
        o if crate::later::handles(o) => crate::later::exec(sys, now_ms, o, &mut parts),
        o if crate::cmd_ext::handles(o) => crate::cmd_ext::exec(sys, now_ms, o, &mut parts),
        "lamp_add" => {
            let id: u32 = next_num(&mut parts, "id")?;
            let tier: u8 = next_num(&mut parts, "tier")?;
            let origin = Cell {
                x: next_num(&mut parts, "x")?,
                y: next_num(&mut parts, "y")?,
                z: next_num(&mut parts, "z")?,
            };
            let facing = parse_dir(parts.next().ok_or("缺少朝向")?)?;
            ensure_end(&mut parts)?;
            if !matches!(tier, 1 | 2) || sys.lamps.contains_key(&id) {
                return Err("灯具编号重复或等级仅支持 1 或 2".into());
            }
            sys.lamps.insert(
                id,
                LampEntry {
                    lamp: Lamp { tier, on: false },
                    origin,
                    facing,
                    on_ms: 0,
                },
            );
            sys.dirty = true;
            Ok(Vec::new())
        }
        "lamp_switch" => {
            let id: u32 = next_num(&mut parts, "id")?;
            let on_flag: u8 = next_num(&mut parts, "on")?;
            ensure_end(&mut parts)?;
            if on_flag > 1 {
                return Err("开关标志仅支持 0 或 1".into());
            }
            if !sys.lamps.contains_key(&id) {
                return Err("指定灯具不存在".into());
            }
            // 先按旧开关状态结算到命令毫秒，再修改灯具状态。
            sys.settle(now_ms);
            sys.lamps.get_mut(&id).unwrap().lamp.on = on_flag == 1;
            sys.dirty = true;
            Ok(Vec::new())
        }
        "darkness_set" => {
            let want = match parts.next().ok_or("缺少暗度档位")? {
                "standard" => Darkness::Standard,
                "dim" => Darkness::Dim,
                "black" => Darkness::Black,
                other => return Err(format!("未知夜间暗度：{other}")),
            };
            ensure_end(&mut parts)?;
            sys.darkness = set_darkness(sys.darkness, want).map_err(|e| e.to_string())?;
            sys.dirty = true;
            Ok(Vec::new())
        }
        _ => Err(format!("未知装备命令：{op}")),
    }?;
    sys.settle(now_ms);
    Ok(result)
}
