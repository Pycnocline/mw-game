//! 谐质装备的二进制存档：版本、按玩家编号升序的装备，每件带存在位。

use crate::gear::{MagicGear, PlayerGear};
use mw_magic::magic_misc_later::{Nourish, Pouch, Shield, SingleBag, Swim, POUCH_SLOTS};

const VERSION: u8 = 1;

fn put_str(out: &mut Vec<u8>, s: &str) {
    out.extend((s.len() as u16).to_le_bytes());
    out.extend(s.as_bytes());
}

pub(crate) fn encode_gear(g: &MagicGear) -> Vec<u8> {
    let mut o = vec![VERSION];
    o.extend((g.players.len() as u32).to_le_bytes());
    for (id, p) in &g.players {
        o.extend(id.to_le_bytes());
        let flags = [
            p.shield.is_some(),
            p.nourish.is_some(),
            p.reach,
            p.swim.is_some(),
            p.pouch.is_some(),
            p.bag.is_some(),
        ];
        o.push(
            flags
                .iter()
                .enumerate()
                .fold(0, |a, (i, f)| a | (u8::from(*f) << i)),
        );
        if let Some((s, t)) = &p.shield {
            let (left, quiet) = s.parts();
            o.extend(left.to_le_bytes());
            o.extend(quiet.to_le_bytes());
            o.extend(t.to_le_bytes());
        }
        if let Some((n, t)) = &p.nourish {
            o.extend(n.cooldown_ms().to_le_bytes());
            o.extend(t.to_le_bytes());
        }
        if let Some((s, t)) = &p.swim {
            let (on, carry) = s.parts();
            o.push(u8::from(on));
            o.extend(carry.to_le_bytes());
            o.extend(t.to_le_bytes());
        }
        if let Some(pouch) = &p.pouch {
            for slot in pouch.slots() {
                match slot {
                    Some((k, c)) => {
                        o.push(1);
                        put_str(&mut o, k);
                        o.extend(c.to_le_bytes());
                    }
                    None => o.push(0),
                }
            }
        }
        if let Some(b) = &p.bag {
            put_str(&mut o, b.block().unwrap_or(""));
            o.extend(b.count().to_le_bytes());
        }
    }
    o
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], String> {
        if self.0.len() < n {
            return Err("存档过短".into());
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Ok(a)
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn u64(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    fn string(&mut self) -> Result<String, String> {
        let n = u16::from_le_bytes(self.take(2)?.try_into().unwrap());
        std::str::from_utf8(self.take(usize::from(n))?)
            .map(str::to_owned)
            .map_err(|_| "存档文本无效".into())
    }
}

fn player(r: &mut Reader<'_>) -> Result<PlayerGear, String> {
    let f = r.u8()?;
    if f >> 6 != 0 {
        return Err("装备标志无效".into());
    }
    let has = |i: u8| f & (1 << i) != 0;
    let mut p = PlayerGear {
        reach: has(2),
        ..Default::default()
    };
    if has(0) {
        let (left, quiet, t) = (r.u32()?, r.u64()?, r.u64()?);
        p.shield = Some((Shield::from_parts(left, quiet).ok_or("护盾量无效")?, t));
    }
    if has(1) {
        let (cd, t) = (r.u64()?, r.u64()?);
        p.nourish = Some((Nourish::from_cooldown(cd), t));
    }
    if has(3) {
        let (on, carry, t) = (r.u8()?, r.u64()?, r.u64()?);
        let s = Swim::from_parts(on != 0, carry).ok_or("水行余量无效")?;
        p.swim = Some((s, t));
    }
    if has(4) {
        let mut slots = Vec::with_capacity(POUCH_SLOTS);
        for _ in 0..POUCH_SLOTS {
            slots.push(match r.u8()? {
                0 => None,
                1 => Some((r.string()?, r.u32()?)),
                _ => return Err("收纳格标志无效".into()),
            });
        }
        p.pouch = Some(Pouch::from_slots(slots).ok_or("收纳袋内容无效")?);
    }
    if has(5) {
        let (name, count) = (r.string()?, r.u32()?);
        let block = (!name.is_empty()).then_some(name);
        p.bag = Some(SingleBag::from_parts(block, count).ok_or("单品囊内容无效")?);
    }
    Ok(p)
}

pub(crate) fn decode_gear(bytes: &[u8]) -> Result<MagicGear, String> {
    let mut r = Reader(bytes);
    if r.u8()? != VERSION {
        return Err("存档版本不符".into());
    }
    let mut g = MagicGear::default();
    for _ in 0..r.u32()? {
        let id = r.u64()?;
        if g.players.insert(id, player(&mut r)?).is_some() {
            return Err("玩家重复".into());
        }
    }
    if !r.0.is_empty() {
        return Err("存档有多余字节".into());
    }
    Ok(g)
}
