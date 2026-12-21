//! 动力服后期：装卸部件、电量记账、电池充电、电钻、推进、护盾、急救与状态面板。

use super::suit_state::{known_capacity, slot_index, tier_of, SuitLater};
use crate::commands::{ensure_end, next_num, Parts};
use crate::system::GearSystem;
use mw_gear::tools_powered_suit_later::{
    add_vials, dig, distribute, shield_absorb, thrust, DrillMode, MedkitError, PowerCell,
    SuitError, SuitSlot, ThrusterMode, BATTERY_T2_CHARGE_PER_S,
};

pub(crate) use super::suit_state::view;
pub use super::suit_state::{SuitLaterView, SuitPartView};

const OPS: [&str; 13] = [
    "suit_fit",
    "suit_remove",
    "suit_power",
    "suit_charge",
    "suit_switch",
    "suit_dig",
    "suit_thrust",
    "suit_hover",
    "suit_relay",
    "suit_shield",
    "suit_vials",
    "suit_medkit",
    "suit_status",
];

pub(crate) fn handles(op: &str) -> bool {
    OPS.contains(&op)
}

fn slot_arg(parts: &mut Parts<'_>) -> Result<u8, String> {
    let key = parts.next().ok_or("缺少槽位")?;
    (0..4u8)
        .find(|&i| super::suit_state::slot_key(i) == key)
        .ok_or_else(|| format!("未知槽位：{key}"))
}

fn flag(parts: &mut Parts<'_>, name: &str) -> Result<bool, String> {
    match next_num::<u8>(parts, name)? {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(format!("参数 {name} 只能是 0 或 1")),
    }
}

/// 取一个已装且开着的部件的电池。
fn live(s: &mut SuitLater, slot: SuitSlot) -> Result<&mut PowerCell, String> {
    let p = s
        .parts
        .get_mut(&slot_index(slot))
        .ok_or("该槽位没有装部件")?;
    if !p.enabled {
        return Err("该部件已关闭".into());
    }
    Ok(&mut p.cell)
}

pub(crate) fn exec(
    sys: &mut GearSystem,
    now_ms: u64,
    op: &str,
    parts: &mut Parts<'_>,
) -> Result<Vec<u8>, String> {
    let s = &mut sys.later.suit;
    let out = match op {
        "suit_fit" => {
            let id = parts.next().ok_or("缺少部件")?.to_string();
            let given: Option<u32> = parts
                .next()
                .map(|v| v.parse().map_err(|_| "容量非法"))
                .transpose()?;
            ensure_end(parts)?;
            let cap = known_capacity(&id).or(given).filter(|c| *c > 0);
            s.fit(&id, cap.ok_or("该部件的容量登记册未给，须传入容量")?)?;
            Vec::new()
        }
        "suit_remove" => {
            let slot = slot_arg(parts)?;
            ensure_end(parts)?;
            s.parts.remove(&slot).ok_or("该槽位没有装部件")?;
            Vec::new()
        }
        "suit_power" => {
            // 外部供电注入：缺世界供电宿主，由调用方给出量。
            let slot = slot_arg(parts)?;
            let amount: u32 = next_num(parts, "amount")?;
            ensure_end(parts)?;
            let p = s.parts.get_mut(&slot).ok_or("该槽位没有装部件")?;
            p.cell.fill(amount).to_le_bytes().to_vec()
        }
        "suit_charge" => {
            let secs: u32 = next_num(parts, "secs")?;
            ensure_end(parts)?;
            let mut battery = s
                .parts
                .get(&0)
                .filter(|p| p.enabled)
                .ok_or("没有开着的背包电池")?
                .cell;
            let mut others: Vec<PowerCell> = (1..4)
                .filter_map(|i| s.parts.get(&i))
                .map(|p| p.cell)
                .collect();
            let moved = distribute(&mut battery, BATTERY_T2_CHARGE_PER_S, &mut others, secs);
            s.parts.get_mut(&0).unwrap().cell = battery;
            let present: Vec<u8> = (1..4).filter(|i| s.parts.contains_key(i)).collect();
            for (cell, i) in others.into_iter().zip(present) {
                s.parts.get_mut(&i).unwrap().cell = cell;
            }
            moved.to_le_bytes().to_vec()
        }
        "suit_switch" => {
            let slot = slot_arg(parts)?;
            let on = flag(parts, "on")?;
            ensure_end(parts)?;
            s.parts.get_mut(&slot).ok_or("该槽位没有装部件")?.enabled = on;
            Vec::new()
        }
        "suit_dig" => {
            let mode = match parts.next().ok_or("缺少模式")? {
                "area" => DrillMode::Area,
                "precise" => DrillMode::Precise,
                other => return Err(format!("未知采集模式：{other}")),
            };
            let area: u32 = next_num(parts, "area_blocks")?;
            ensure_end(parts)?;
            let tier = tier_of(&s.parts.get(&1).ok_or("没有装电钻")?.id);
            if !mode.available(tier) {
                return Err("精准模式只给四级电钻".into());
            }
            if !dig(live(s, SuitSlot::Drill)?) {
                return Err("电钻电量不足".into());
            }
            let mut o = mode.blocks_taken(area).to_le_bytes().to_vec();
            o.push(u8::from(mode.drops_block_as_is()));
            o
        }
        "suit_hover" => {
            s.hover_lock = flag(parts, "on")?;
            ensure_end(parts)?;
            Vec::new()
        }
        "suit_thrust" => {
            let mode = match parts.next().ok_or("缺少推进模式")? {
                "ascend" => ThrusterMode::Ascend,
                "hover" => ThrusterMode::Hover,
                "hover_lock" => ThrusterMode::HoverLock,
                "glide" => ThrusterMode::Glide,
                other => return Err(format!("未知推进模式：{other}")),
            };
            let secs: u32 = next_num(parts, "secs")?;
            ensure_end(parts)?;
            if mode == ThrusterMode::HoverLock && !s.hover_lock {
                return Err("悬停开关未开启".into());
            }
            let t = thrust(live(s, SuitSlot::Thruster)?, mode, secs);
            let mut o = t.powered_secs.to_le_bytes().to_vec();
            o.extend(t.used.to_le_bytes());
            o.push(u8::from(t.depleted));
            o
        }
        "suit_relay" => {
            s.relay = flag(parts, "on")?;
            ensure_end(parts)?;
            Vec::new()
        }
        "suit_shield" => {
            let damage: u32 = next_num(parts, "damage")?;
            ensure_end(parts)?;
            let relay = s.relay;
            let a = shield_absorb(live(s, SuitSlot::ShieldChest)?, relay, damage)
                .map_err(|SuitError::NoShieldRelay| "护盾胸甲没有连接护盾中继".to_string())?;
            let mut o = a.blocked.to_le_bytes().to_vec();
            o.extend(a.passed.to_le_bytes());
            o
        }
        "suit_vials" => {
            let n: u32 = next_num(parts, "add")?;
            ensure_end(parts)?;
            let (total, overflow) = add_vials(s.vials, n);
            s.vials = total;
            overflow.to_le_bytes().to_vec()
        }
        "suit_medkit" => {
            let cost: u32 = next_num(parts, "power_cost")?;
            ensure_end(parts)?;
            let mut vials = s.vials;
            let mut cell = *live(s, SuitSlot::Battery)?;
            s.medkit
                .use_once(now_ms, &mut cell, &mut vials, cost)
                .map_err(|e| match e {
                    MedkitError::Cooldown(ms) => format!("急救注射器冷却中，还差 {ms} 毫秒"),
                    MedkitError::NoVial => "没有急救药剂".to_string(),
                    MedkitError::NoPower => "电量不足".to_string(),
                })?;
            s.vials = vials;
            s.parts.get_mut(&0).unwrap().cell = cell;
            Vec::new()
        }
        _ => {
            ensure_end(parts)?;
            return Ok(s.status().join("\n").into_bytes());
        }
    };
    sys.dirty = true;
    Ok(out)
}
