//! 复用规则库的生命、词缀和炮塔编码，额外保存实体位置与待结算时刻。
use super::*;
use mw_runtime::{Reader, Writer};
fn point(r: &mut Reader<'_>) -> Result<[i32; 3], String> {
    Ok([r.i32()?, r.i32()?, r.i32()?])
}
impl Combat {
    pub(super) fn encode(&self) -> Vec<u8> {
        let s = &self.state;
        let mut w = Writer::new();
        w.u64(s.due_ms.unwrap_or(0))
            .u64(s.kills)
            .u32(s.enemies.len() as u32);
        for (&id, e) in &s.enemies {
            let [x, y, z] = e.pos;
            w.u64(id)
                .str(&e.kind)
                .i32(x)
                .i32(y)
                .i32(z)
                .bytes(&e.fighter.encode())
                .bytes(&e.elite.as_ref().map(Elite::encode).unwrap_or_default());
        }
        w.u32(s.towers.len() as u32);
        for (&[x, y, z], t) in &s.towers {
            w.i32(x).i32(y).i32(z).bytes(&t.encode());
        }
        w.finish()
    }
    pub(super) fn decode(&self, bytes: &[u8]) -> Result<Self, String> {
        let mut r = Reader::new(bytes);
        let due = r.u64()?;
        let mut s = CombatSnapshot {
            due_ms: (due != 0).then_some(due),
            kills: r.u64()?,
            ..Default::default()
        };
        for _ in 0..r.u32()? {
            let id = r.u64()?;
            let kind = r.str()?.to_owned();
            let pos = point(&mut r)?;
            let fighter = Fighter::decode(r.bytes()?)?;
            let elite = match r.bytes()? {
                [] => None,
                data => Some(Elite::decode(data)?),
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
