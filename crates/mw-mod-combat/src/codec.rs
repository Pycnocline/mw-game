//! 复用规则库的生命、词缀和炮塔编码，额外保存实体位置与待结算时刻。
use super::*;
use crate::later_codec::{biome_code, biome_from, trait_code, trait_from};
use mw_runtime::{Reader, Writer};
fn point(r: &mut Reader<'_>) -> Result<[i32; 3], String> {
    Ok([r.i32()?, r.i32()?, r.i32()?])
}
impl CombatSystem {
    pub(super) fn encode(&self) -> Vec<u8> {
        let s = &self.state;
        let mut w = Writer::new();
        w.u64(s.due_ms.unwrap_or(0))
            .u64(s.kills)
            .u64(s.spawn_counter)
            .u64(s.last_spawn_ms)
            .u8(u8::from(s.regen_on_hit))
            .u32(s.enemies.len() as u32);
        for (&id, e) in &s.enemies {
            let [x, y, z] = e.pos;
            w.u64(id)
                .str(&e.kind)
                .i32(x)
                .i32(y)
                .i32(z)
                .u64(e.last_attack_ms)
                .bytes(&e.fighter.encode())
                .bytes(&e.elite.as_ref().map(Elite::encode).unwrap_or_default())
                .u8(trait_code(e.trait_))
                .u8(biome_code(e.biome));
        }
        w.u32(s.towers.len() as u32);
        for (&[x, y, z], t) in &s.towers {
            w.i32(x).i32(y).i32(z).bytes(&t.encode());
        }
        s.later.encode(&mut w);
        w.finish()
    }
    /// `version` 为 1 的旧域没有刷怪计数、攻击时刻与再生开关，按零读入。
    pub(super) fn decode(&self, version: u32, bytes: &[u8]) -> Result<Self, String> {
        let mut r = Reader::new(bytes);
        let due = r.u64()?;
        if !matches!(version, 1..=3) {
            return Err("未知战斗版本".into());
        }
        let mut s = CombatSnapshot {
            due_ms: (due != 0).then_some(due),
            kills: r.u64()?,
            ..Default::default()
        };
        if version >= 2 {
            s.spawn_counter = r.u64()?;
            s.last_spawn_ms = r.u64()?;
            s.regen_on_hit = match r.u8()? {
                0 => false,
                1 => true,
                _ => return Err("再生开关非法".into()),
            };
        }
        for _ in 0..r.u32()? {
            let id = r.u64()?;
            let kind = r.str()?.to_owned();
            let pos = point(&mut r)?;
            let last_attack_ms = if version >= 2 { r.u64()? } else { 0 };
            let fighter = Fighter::decode(r.bytes()?)?;
            let elite = match r.bytes()? {
                [] => None,
                data => Some(Elite::decode(data)?),
            };
            let (trait_, biome) = if version == 3 {
                (trait_from(r.u8()?)?, biome_from(r.u8()?)?)
            } else {
                (None, None)
            };
            if !self.known(&kind)
                || fighter.hp == 0
                || fighter.regen_per_s != elite.as_ref().map_or(0, Elite::regen_per_s)
                || s.enemies
                    .insert(
                        id,
                        Hostile {
                            kind,
                            pos,
                            fighter,
                            elite,
                            last_attack_ms,
                            trait_,
                            biome,
                        },
                    )
                    .is_some()
            {
                return Err("存档敌人非法".into());
            }
        }
        for _ in 0..r.u32()? {
            if s.towers
                .insert(point(&mut r)?, Turret::decode(r.bytes()?)?)
                .is_some()
            {
                return Err("炮塔位置重复".into());
            }
        }
        if version == 3 {
            s.later = crate::later::Later::decode(&mut r)?;
        }
        if !r.is_empty() {
            return Err("战斗存档尾部多余".into());
        }
        Ok(Self {
            seed: self.seed,
            table: self.table.clone(),
            state: s,
        })
    }
}
