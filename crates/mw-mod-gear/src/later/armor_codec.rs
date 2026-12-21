//! 后期护甲组的存档编码。

use super::armor_state::{lookups, mod_key, pick, ArmorLater, MODS};
use mw_gear::tools_modular_armor_later::{ArmorPiece, ArmorSlot, Fireproof};
use mw_runtime::{Reader, Writer};

pub(crate) fn write(a: &ArmorLater, w: &mut Writer) {
    w.u32(a.pieces.len() as u32);
    for (&id, p) in &a.pieces {
        w.u32(id)
            .str(p.slot.key())
            .str(p.plate.key())
            .str(p.lining.key())
            .str(p.fastener.key())
            .u32(p.wear)
            .u32(p.mods.len() as u32);
        for m in &p.mods {
            w.str(mod_key(*m));
        }
    }
    w.u32(a.worn.len() as u32);
    for (s, id) in &a.worn {
        w.str(s.key()).u32(*id);
    }
    w.u64(a.fireproof.ready_at_ms());
}

pub(crate) fn read(r: &mut Reader<'_>) -> Result<ArmorLater, String> {
    let (plates, linings, fasteners, slots) = lookups();
    let mut a = ArmorLater::default();
    for _ in 0..r.u32()? {
        let id = r.u32()?;
        let slot = pick(&slots, ArmorSlot::key, r.str()?).ok_or("护甲部位非法")?;
        let plate = pick(&plates, |p| p.key(), r.str()?).ok_or("甲片材料非法")?;
        let lining = pick(&linings, |l| l.key(), r.str()?).ok_or("衬里非法")?;
        let fastener = pick(&fasteners, |f| f.key(), r.str()?).ok_or("扣件非法")?;
        let wear = r.u32()?;
        let mut p = ArmorPiece::assemble(slot, plate, lining, fastener, slot.plate_count())
            .map_err(|_| "护甲记录非法")?;
        if wear > p.max_durability() {
            return Err("护甲磨损超过耐久".into());
        }
        p.wear = wear;
        for _ in 0..r.u32()? {
            let m = pick(&MODS, mod_key, r.str()?).ok_or("改装件非法")?;
            p.install(m)
                .map_err(|e| format!("护甲改装记录无效：{e:?}"))?;
        }
        if a.pieces.insert(id, p).is_some() {
            return Err("护甲编号重复".into());
        }
    }
    for _ in 0..r.u32()? {
        let slot = pick(&slots, ArmorSlot::key, r.str()?).ok_or("穿着部位非法")?;
        let id = r.u32()?;
        if a.pieces.get(&id).map(|p| p.slot) != Some(slot) || a.worn.insert(slot, id).is_some() {
            return Err("穿着记录无效".into());
        }
    }
    a.fireproof = Fireproof::from_ready_at_ms(r.u64()?);
    Ok(a)
}
