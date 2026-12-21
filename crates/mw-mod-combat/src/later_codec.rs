//! 后期状态的存档编码，接在 `base:combat` v3 的炮塔段之后。
use crate::later::{Later, Loot};
use mw_combat::tools_base_turrets_later::{Kind as CKind, SnareTrap, Tower};
use mw_combat::tools_mob_variants_later::{Biome, Trait};
use mw_combat::AngerBoard;
use mw_runtime::{Reader, Writer};

pub(super) fn trait_code(t: Option<Trait>) -> u8 {
    t.map_or(0, |t| {
        1 + Trait::ALL.iter().position(|&x| x == t).unwrap() as u8
    })
}
pub(super) fn trait_from(code: u8) -> Result<Option<Trait>, String> {
    match code {
        0 => Ok(None),
        n => Trait::ALL
            .get(usize::from(n) - 1)
            .copied()
            .map(Some)
            .ok_or("特性编号无效".into()),
    }
}
pub(super) fn biome_code(b: Option<Biome>) -> u8 {
    b.map_or(0, |b| if b == Biome::Desert { 1 } else { 2 })
}
pub(super) fn biome_from(code: u8) -> Result<Option<Biome>, String> {
    match code {
        0 => Ok(None),
        1 => Ok(Some(Biome::Desert)),
        2 => Ok(Some(Biome::Frost)),
        _ => Err("地区编号无效".into()),
    }
}
fn point(r: &mut Reader<'_>) -> Result<[i32; 3], String> {
    Ok([r.i32()?, r.i32()?, r.i32()?])
}
fn put(w: &mut Writer, p: [i32; 3]) {
    w.i32(p[0]).i32(p[1]).i32(p[2]);
}

impl Later {
    pub(super) fn encode(&self, w: &mut Writer) {
        w.u32(self.traits.len() as u32);
        for (mob, &t) in &self.traits {
            w.str(mob).u8(trait_code(Some(t)));
        }
        w.bytes(&self.anger.encode());
        w.u32(self.guards.len() as u32);
        for (&id, (kind, pos)) in &self.guards {
            w.u64(id).str(kind);
            put(w, *pos);
        }
        w.u32(self.protection.len() as u32);
        for (&id, &(joined, struck)) in &self.protection {
            w.u64(id).u64(joined).u8(u8::from(struck));
        }
        w.u32(self.rigs.len() as u32);
        for (&pos, t) in &self.rigs {
            put(w, pos);
            w.bytes(&t.encode());
        }
        w.u32(self.snares.len() as u32);
        for (&pos, s) in &self.snares {
            put(w, pos);
            w.u8(u8::from(s.armed()));
        }
        w.u32(self.loot.len() as u32);
        for l in &self.loot {
            w.u64(l.entity).str(&l.kind);
            put(w, l.pos);
            w.u32(l.items.len() as u32);
            for (item, few) in &l.items {
                w.str(item).u8(u8::from(*few));
            }
        }
        self.sites.encode(w);
        w.u32(self.hounds.len() as u32);
        for (&id, h) in &self.hounds {
            w.u64(id).bytes(&h.encode());
        }
    }
    pub(super) fn decode(r: &mut Reader<'_>) -> Result<Self, String> {
        let mut l = Later::default();
        for _ in 0..r.u32()? {
            let mob = r.str()?.to_owned();
            let t = trait_from(r.u8()?)?.ok_or("特性缺失")?;
            if l.traits.insert(mob, t).is_some() {
                return Err("特性重复".into());
            }
        }
        l.anger = AngerBoard::decode(r.bytes()?)?;
        for _ in 0..r.u32()? {
            let id = r.u64()?;
            let kind = r.str()?.to_owned();
            if l.guards.insert(id, (kind, point(r)?)).is_some() {
                return Err("守护生物重复".into());
            }
        }
        for _ in 0..r.u32()? {
            let (id, joined) = (r.u64()?, r.u64()?);
            let struck = match r.u8()? {
                0 => false,
                1 => true,
                _ => return Err("保护标记非法".into()),
            };
            l.protection.insert(id, (joined, struck));
        }
        for _ in 0..r.u32()? {
            if l.rigs
                .insert(point(r)?, Tower::decode(r.bytes()?)?)
                .is_some()
            {
                return Err("守卫塔位置重复".into());
            }
        }
        for _ in 0..r.u32()? {
            let pos = point(r)?;
            let mut s = SnareTrap::default();
            match r.u8()? {
                1 => {}
                0 => {
                    s.step_on(CKind::Surface);
                }
                _ => return Err("捕兽夹标记非法".into()),
            }
            l.snares.insert(pos, s);
        }
        for _ in 0..r.u32()? {
            let (entity, kind) = (r.u64()?, r.str()?.to_owned());
            let pos = point(r)?;
            let mut items = Vec::new();
            for _ in 0..r.u32()? {
                items.push((r.str()?.to_owned(), r.u8()? == 1));
            }
            l.loot.push(Loot {
                entity,
                kind,
                pos,
                items,
            });
        }
        l.sites = crate::sites::Sites::decode(r)?;
        for _ in 0..r.u32()? {
            let id = r.u64()?;
            if l.hounds
                .insert(id, mw_combat::Hound::decode(r.bytes()?)?)
                .is_some()
            {
                return Err("工作犬重复".into());
            }
        }
        Ok(l)
    }
}
