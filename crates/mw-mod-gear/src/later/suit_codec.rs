//! 动力服后期组的存档编码。

use super::suit_state::{slot_index, SuitLater};
use mw_gear::tools_powered_suit_later::{slot_of, Medkit, PowerCell, VIAL_CAP};
use mw_runtime::{Reader, Writer};

pub(crate) fn write(s: &SuitLater, w: &mut Writer) {
    w.u32(s.parts.len() as u32);
    for p in s.parts.values() {
        w.str(&p.id)
            .u32(u32::from(p.enabled))
            .u32(p.cell.charge)
            .u32(p.cell.capacity);
    }
    w.u32(u32::from(s.relay))
        .u32(u32::from(s.hover_lock))
        .u32(s.vials)
        .u64(s.medkit.ready_at_ms());
}

fn flag(r: &mut Reader<'_>) -> Result<bool, String> {
    match r.u32()? {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err("动力服开关标志非法".into()),
    }
}

pub(crate) fn read(r: &mut Reader<'_>) -> Result<SuitLater, String> {
    let mut s = SuitLater::default();
    for _ in 0..r.u32()? {
        let id = r.str()?.to_string();
        let slot = slot_of(&id).map(slot_index).ok_or("动力服部件记录非法")?;
        let enabled = flag(r)?;
        let (charge, capacity) = (r.u32()?, r.u32()?);
        if capacity == 0 || charge > capacity || s.parts.contains_key(&slot) {
            return Err("动力服电量记录非法".into());
        }
        s.fit(&id, capacity)?;
        let p = s.parts.get_mut(&slot).ok_or("动力服部件记录非法")?;
        p.enabled = enabled;
        p.cell = PowerCell { charge, capacity };
    }
    s.relay = flag(r)?;
    s.hover_lock = flag(r)?;
    s.vials = r.u32()?;
    if s.vials > VIAL_CAP {
        return Err("急救药剂数超过上限".into());
    }
    s.medkit = Medkit::from_ready_at_ms(r.u64()?);
    Ok(s)
}
