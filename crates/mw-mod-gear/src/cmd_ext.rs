//! 工具改装、修补包、特性结算、训练木桩与饰品栏命令。

use crate::commands::{ensure_end, next_num};
use crate::system::{GearSystem, ToolEvent};
use mw_gear::tools_accessory_slots::trinket;
use mw_gear::tools_modular_tools_3::{KitError, Mod};
use mw_gear::tools_tool_material_traits_later::{attack_with, ore_drop};
use mw_gear::{break_time_ms, Shape};

type Parts<'a> = std::str::SplitAsciiWhitespace<'a>;

const OPS: [&str; 8] = [
    "tool_mod",
    "kit_use",
    "tool_dig",
    "tool_attack",
    "tool_ore",
    "dummy_hit",
    "trinket_equip",
    "trinket_unequip",
];

pub(crate) fn handles(op: &str) -> bool {
    OPS.contains(&op)
}

/// 记一次耗耐久（坚韧免扣在内）并发出事件。调用方须先确认工具存在且未损坏。
fn wear_once(sys: &mut GearSystem, id: u32) -> Result<(), String> {
    let (stats, traits) = sys.tool_stats(id)?;
    let charged = sys.extras.entry(id).or_default().tough.spend_n(&traits, 1);
    let tool = sys.tools.get_mut(&id).ok_or("指定工具不存在")?;
    let broken = tool.use_once(stats.durability, charged);
    let remaining = tool.remaining(stats.durability);
    sys.queued.push(ToolEvent {
        tool_id: id,
        broken,
        remaining,
    });
    sys.dirty = true;
    Ok(())
}

/// 一次近战命中：未损坏的剑或矛，伤害为基础值加锋利加成，耗一次耐久。
fn strike(sys: &mut GearSystem, id: u32, base: u32) -> Result<u32, String> {
    let (stats, traits) = sys.tool_stats(id)?;
    let tool = &sys.tools[&id];
    if !matches!(tool.parts.shape, Shape::Sword | Shape::Spear) {
        return Err("只有剑与矛可以近战命中".into());
    }
    if tool.is_broken(stats.durability) {
        return Err("工具已损坏".into());
    }
    let damage = attack_with(base, &traits);
    wear_once(sys, id)?;
    Ok(damage)
}

pub(crate) fn exec(
    sys: &mut GearSystem,
    now_ms: u64,
    op: &str,
    parts: &mut Parts<'_>,
) -> Result<Vec<u8>, String> {
    match op {
        "tool_mod" => {
            let id: u32 = next_num(parts, "id")?;
            let kind = parts.next().ok_or("缺少改装件种类")?;
            let m = match kind {
                "haste" => Mod::Haste(next_num(parts, "level")?),
                "reinforce" => Mod::Reinforce(next_num(parts, "level")?),
                "timber" => Mod::Timber,
                _ => return Err(format!("未知改装件：{kind}")),
            };
            ensure_end(parts)?;
            let shape = sys.tools.get(&id).ok_or("指定工具不存在")?.parts.shape;
            sys.extras
                .entry(id)
                .or_default()
                .mods
                .install(m, shape)
                .map_err(|e| format!("无法安装改装件：{e:?}"))?;
            sys.dirty = true;
            Ok(Vec::new())
        }
        "kit_use" => {
            let id: u32 = next_num(parts, "id")?;
            let day: u64 = next_num(parts, "day")?;
            ensure_end(parts)?;
            let max = sys.tool_stats(id)?.0.durability;
            let tool = sys.tools.get_mut(&id).ok_or("指定工具不存在")?;
            let restored =
                sys.kits
                    .use_kit(u64::from(id), day, tool, max)
                    .map_err(|e| match e {
                        KitError::DailyLimit => "这把工具今天的修补包次数已用完".to_string(),
                        KitError::NothingToRepair => "工具没有磨损".to_string(),
                    })?;
            sys.queued.push(ToolEvent {
                tool_id: id,
                broken: tool.is_broken(max),
                remaining: tool.remaining(max),
            });
            sys.dirty = true;
            Ok(restored.to_le_bytes().to_vec())
        }
        "tool_dig" => {
            let id: u32 = next_num(parts, "id")?;
            let level: u8 = next_num(parts, "level")?;
            let value: u32 = next_num(parts, "value")?;
            ensure_end(parts)?;
            if value == 0 {
                return Err("方块硬度值必须大于 0".into());
            }
            let (stats, _) = sys.tool_stats(id)?;
            if !sys.tools[&id].can_mine(&stats, level) {
                return Err("工具已损坏或硬度等级不足".into());
            }
            let eff = sys.loadout.dig_efficiency(stats.efficiency);
            wear_once(sys, id)?;
            Ok(break_time_ms(value, eff).to_le_bytes().to_vec())
        }
        "tool_attack" => {
            let id: u32 = next_num(parts, "id")?;
            let base: u32 = next_num(parts, "base")?;
            ensure_end(parts)?;
            Ok(strike(sys, id, base)?.to_le_bytes().to_vec())
        }
        "dummy_hit" => {
            let dummy: u32 = next_num(parts, "dummy")?;
            let id: u32 = next_num(parts, "id")?;
            let base: u32 = next_num(parts, "base")?;
            ensure_end(parts)?;
            let damage = strike(sys, id, base)?;
            let d = sys.dummies.entry(dummy).or_default();
            d.hit(now_ms, damage);
            d.damage_per_second(now_ms);
            Ok(damage.to_le_bytes().to_vec())
        }
        "tool_ore" => {
            let id: u32 = next_num(parts, "id")?;
            let ore = parts.next().ok_or("缺少矿石")?.to_string();
            let smelted = parts.next().ok_or("缺少熔炼产物（无则写 -）")?.to_string();
            ensure_end(parts)?;
            let (_, traits) = sys.tool_stats(id)?;
            let smelted = (smelted != "-").then_some(smelted.as_str());
            Ok(ore_drop(&traits, &ore, smelted).as_bytes().to_vec())
        }
        "trinket_equip" => {
            let id = parts.next().ok_or("缺少饰品")?;
            ensure_end(parts)?;
            let t = trinket(id).ok_or("未知饰品")?;
            if sys.loadout.worn().iter().any(|w| w.id == id) {
                return Err("该饰品已戴上".into());
            }
            sys.loadout.equip(t).map_err(|_| "该槽类的槽位已满")?;
            sys.dirty = true;
            Ok(Vec::new())
        }
        _ => {
            let id = parts.next().ok_or("缺少饰品")?;
            ensure_end(parts)?;
            if !sys.loadout.unequip(id) {
                return Err("该饰品未戴上".into());
            }
            sys.dirty = true;
            Ok(Vec::new())
        }
    }
}
