//! 后期护甲：整件组装、穿脱、磨损与修复、改装件、坠落与防火结算、整套加成。

use super::armor_state::{lookups, mod_key, pick, ArmorLater, MODS};
use crate::commands::{ensure_end, next_num, Parts};
use crate::system::GearSystem;
use mw_gear::tools_modular_armor_later::{
    fall_damage, wear_with_set_bonus, ArmorError, ArmorPiece, ArmorSlot,
};

pub(crate) use super::armor_state::view;
pub use super::armor_state::{ArmorLaterView, ArmorPieceView};

const OPS: [&str; 9] = [
    "armor_assemble",
    "armor_mod",
    "armor_equip",
    "armor_unequip",
    "armor_wear",
    "armor_repair",
    "armor_fall",
    "armor_lava",
    "armor_scrap",
];

pub(crate) fn handles(op: &str) -> bool {
    OPS.contains(&op)
}

fn piece(a: &mut ArmorLater, id: u32) -> Result<&mut ArmorPiece, String> {
    a.pieces.get_mut(&id).ok_or_else(|| "指定护甲不存在".into())
}

fn word<'a>(parts: &mut Parts<'a>, what: &str) -> Result<&'a str, String> {
    parts.next().ok_or_else(|| format!("缺少{what}"))
}

pub(crate) fn exec(
    sys: &mut GearSystem,
    now_ms: u64,
    op: &str,
    parts: &mut Parts<'_>,
) -> Result<Vec<u8>, String> {
    let a = &mut sys.later.armor;
    let (plates, linings, fasteners, slots) = lookups();
    let out = match op {
        "armor_assemble" => {
            let id: u32 = next_num(parts, "id")?;
            let slot = pick(&slots, ArmorSlot::key, word(parts, "部位")?).ok_or("未知部位")?;
            let plate =
                pick(&plates, |p| p.key(), word(parts, "甲片材料")?).ok_or("未知甲片材料")?;
            let lining = pick(&linings, |l| l.key(), word(parts, "衬里")?).ok_or("未知衬里")?;
            let fastener = pick(&fasteners, |f| f.key(), word(parts, "扣件")?).ok_or("未知扣件")?;
            let count: u32 = next_num(parts, "plates")?;
            ensure_end(parts)?;
            if a.pieces.contains_key(&id) {
                return Err("护甲编号已存在".into());
            }
            let p = ArmorPiece::assemble(slot, plate, lining, fastener, count).map_err(
                |e| match e {
                    ArmorError::NotEnoughPlates { need, have } => {
                        format!("甲片不足：需要 {need} 份，给了 {have} 份")
                    }
                    _ => "组装失败".into(),
                },
            )?;
            a.pieces.insert(id, p);
            Vec::new()
        }
        "armor_mod" => {
            let id: u32 = next_num(parts, "id")?;
            let m = pick(&MODS, mod_key, word(parts, "改装件")?).ok_or("未知改装件")?;
            ensure_end(parts)?;
            piece(a, id)?.install(m).map_err(|e| match e {
                ArmorError::ModSlotsFull => "两个改装槽都满了".to_string(),
                _ => "该改装件不能装在这个部位".to_string(),
            })?;
            Vec::new()
        }
        "armor_equip" => {
            let id: u32 = next_num(parts, "id")?;
            ensure_end(parts)?;
            let slot = piece(a, id)?.slot;
            a.worn.insert(slot, id);
            Vec::new()
        }
        "armor_unequip" => {
            let slot = pick(&slots, ArmorSlot::key, word(parts, "部位")?).ok_or("未知部位")?;
            ensure_end(parts)?;
            a.worn.remove(&slot).ok_or("该部位没有穿护甲")?;
            Vec::new()
        }
        "armor_wear" => {
            let id: u32 = next_num(parts, "id")?;
            let raw: u32 = next_num(parts, "wear")?;
            ensure_end(parts)?;
            let worn = a.active();
            let p = piece(a, id)?;
            // 整套加成按当前穿着的未损坏护甲判定；脱下的护甲照原样磨损。
            let amount = wear_with_set_bonus(raw, &worn);
            p.take_wear(amount).to_le_bytes().to_vec()
        }
        "armor_repair" => {
            let id: u32 = next_num(parts, "id")?;
            let amount: u32 = next_num(parts, "amount")?;
            ensure_end(parts)?;
            piece(a, id)?.repair(amount).to_le_bytes().to_vec()
        }
        "armor_fall" => {
            let base: u32 = next_num(parts, "base")?;
            ensure_end(parts)?;
            fall_damage(base, &a.active()).to_le_bytes().to_vec()
        }
        "armor_lava" => {
            ensure_end(parts)?;
            let has = a
                .active()
                .iter()
                .any(|p| p.has(mw_gear::tools_modular_armor_later::ArmorMod::Fireproof));
            vec![u8::from(has && a.fireproof.absorb(now_ms))]
        }
        _ => {
            let id: u32 = next_num(parts, "id")?;
            ensure_end(parts)?;
            let slot = piece(a, id)?.slot;
            if a.worn.get(&slot) == Some(&id) {
                return Err("穿着中的护甲不能拆解".into());
            }
            a.pieces.remove(&id);
            Vec::new()
        }
    };
    sys.dirty = true;
    Ok(out)
}
