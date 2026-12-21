//! 工具附加状态、饰品栏、修补包台账与木桩的存档编码，接在主存档之后。

use crate::extra::ToolExtra;
use crate::system::GearSystem;
use mw_gear::tools_accessory_slots::{trinket, Loadout};
use mw_gear::tools_modular_tools_3::{KitLedger, Mod};
use mw_gear::tools_tool_material_traits_later::{RegenClock, ToughCounter, TrainingDummy};
use mw_gear::ToolState;
use mw_runtime::{Reader, Writer};
use std::collections::BTreeMap;

/// 恢复出的附加状态。
pub(crate) struct Ext {
    pub extras: BTreeMap<u32, ToolExtra>,
    pub loadout: Loadout,
    pub kits: KitLedger,
    pub dummies: BTreeMap<u32, TrainingDummy>,
}

pub(crate) fn write(sys: &GearSystem, w: &mut Writer) {
    w.u32(sys.extras.len() as u32);
    for (&id, ex) in &sys.extras {
        w.u32(id).u32(ex.tough.uses()).u64(ex.regen.acc_ms());
        let mods = ex.mods.installed();
        w.u32(mods.len() as u32);
        for m in mods {
            let (tag, level) = match *m {
                Mod::Haste(l) => (0, l),
                Mod::Reinforce(l) => (1, l),
                Mod::Timber => (2, 0),
            };
            w.u32(tag).u32(u32::from(level));
        }
    }
    let worn = sys.loadout.worn();
    w.u32(worn.len() as u32);
    for t in worn {
        w.str(&t.id);
    }
    let kits = sys.kits.entries();
    w.u32(kits.len() as u32);
    for (tool, day, n) in kits {
        w.u64(tool).u64(day).u32(n);
    }
    w.u32(sys.dummies.len() as u32);
    for (&id, d) in &sys.dummies {
        w.u32(id).u64(d.total_damage());
        match d.last_hit() {
            Some(v) => w.u32(1).u32(v),
            None => w.u32(0).u32(0),
        };
        let recent = d.recent();
        w.u32(recent.len() as u32);
        for (t, dmg) in recent {
            w.u64(t).u32(dmg);
        }
    }
}

pub(crate) fn read(r: &mut Reader<'_>, tools: &BTreeMap<u32, ToolState>) -> Result<Ext, String> {
    let mut extras = BTreeMap::new();
    for _ in 0..r.u32()? {
        let id = r.u32()?;
        let tool = tools.get(&id).ok_or("附加状态指向不存在的工具")?;
        let mut ex = ToolExtra {
            tough: ToughCounter::from_uses(r.u32()?),
            regen: RegenClock::from_acc_ms(r.u64()?),
            ..ToolExtra::default()
        };
        for _ in 0..r.u32()? {
            let (tag, level) = (r.u32()?, r.u32()?);
            let level = u8::try_from(level).map_err(|_| "改装件等级非法")?;
            let m = match tag {
                0 => Mod::Haste(level),
                1 => Mod::Reinforce(level),
                2 => Mod::Timber,
                _ => return Err("改装件种类非法".into()),
            };
            ex.mods
                .install(m, tool.parts.shape)
                .map_err(|e| format!("改装件记录无效：{e:?}"))?;
        }
        if extras.insert(id, ex).is_some() {
            return Err("附加状态编号重复".into());
        }
    }
    let mut loadout = Loadout::default();
    for _ in 0..r.u32()? {
        let t = trinket(r.str()?).ok_or("饰品记录无效")?;
        loadout
            .equip(t)
            .map_err(|e| format!("饰品栏记录无效：{e:?}"))?;
    }
    let mut entries = Vec::new();
    for _ in 0..r.u32()? {
        entries.push((r.u64()?, r.u64()?, r.u32()?));
    }
    let mut dummies = BTreeMap::new();
    for _ in 0..r.u32()? {
        let id = r.u32()?;
        let total = r.u64()?;
        let (flag, last) = (r.u32()?, r.u32()?);
        if flag > 1 {
            return Err("木桩记录非法".into());
        }
        let mut recent = Vec::new();
        for _ in 0..r.u32()? {
            recent.push((r.u64()?, r.u32()?));
        }
        let d = TrainingDummy::from_parts(recent, (flag == 1).then_some(last), total);
        dummies.insert(id, d);
    }
    Ok(Ext {
        extras,
        loadout,
        kits: KitLedger::from_entries(&entries),
        dummies,
    })
}
