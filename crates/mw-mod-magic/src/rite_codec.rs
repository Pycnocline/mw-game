//! 仪式祭台的二进制存档：版本、环境储量（规则库自带的快照）、供奉物、启动记录。

use crate::altar_field::Field;
use crate::rite_altar::RiteAltar;
use mw_rites::{EnvAltar, RiteState};
use mw_runtime::sites::world_link::Outbox;
use std::collections::BTreeMap;

const VERSION: u8 = 4;

fn put_str(out: &mut Vec<u8>, s: &str) {
    out.extend((s.len() as u16).to_le_bytes());
    out.extend(s.as_bytes());
}

pub(crate) fn encode_altar(a: &RiteAltar) -> Vec<u8> {
    let mut out = vec![VERSION];
    let env = a.env.to_bytes();
    out.extend((env.len() as u32).to_le_bytes());
    out.extend(env);
    out.push(a.offerings.len() as u8);
    for (item, n) in &a.offerings {
        put_str(&mut out, item);
        out.extend(n.to_le_bytes());
    }
    out.extend(a.launched.to_le_bytes());
    match &a.last {
        Some(r) => {
            out.push(1);
            put_str(&mut out, r);
        }
        None => out.push(0),
    }
    out.extend(a.echo_wait_ms.to_le_bytes());
    out.extend(a.calm_left_ms.to_le_bytes());
    out.extend(a.calm_radius.to_le_bytes());
    encode_field(&mut out, &a.field);
    out
}

fn put_ids(out: &mut Vec<u8>, ids: &[u32]) {
    out.push(ids.len() as u8);
    ids.iter().for_each(|i| out.extend(i.to_le_bytes()));
}

fn encode_field(out: &mut Vec<u8>, f: &Field) {
    out.extend(f.wait_ms.to_le_bytes());
    put_ids(out, &f.scan);
    out.push(f.rings.len() as u8);
    for (id, ring) in &f.rings {
        out.extend(id.to_le_bytes());
        out.push(*ring);
    }
    out.push(f.complete);
    put_ids(out, &f.grow);
    out.push(f.tally.len() as u8);
    for (name, n) in &f.tally {
        put_str(out, name);
        out.extend(n.to_le_bytes());
    }
    out.push(f.queue.len() as u8);
    for (offset, stage) in &f.queue {
        offset.iter().for_each(|v| out.extend(v.to_le_bytes()));
        out.push(*stage);
    }
    f.out.encode_into(out);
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
    fn string(&mut self) -> Result<String, String> {
        let n = u16::from_le_bytes(self.take(2)?.try_into().unwrap());
        let s = std::str::from_utf8(self.take(usize::from(n))?).map_err(|_| "文本无效")?;
        if !mw_runtime::valid_id(s) {
            return Err("标识无效".into());
        }
        Ok(s.to_owned())
    }
    fn ids(&mut self) -> Result<Vec<u32>, String> {
        (0..self.u8()?).map(|_| self.u32()).collect()
    }
    fn field(&mut self) -> Result<Field, String> {
        let wait_ms = u64::from_le_bytes(self.take(8)?.try_into().unwrap());
        let scan = self.ids()?;
        let rings = (0..self.u8()?)
            .map(|_| Ok((self.u32()?, self.u8()?)))
            .collect::<Result<Vec<_>, String>>()?;
        let complete = self.u8()?;
        if complete >= 8 || rings.iter().any(|r| r.1 >= 3) {
            return Err("法阵记录无效".into());
        }
        let grow = self.ids()?;
        let mut tally = BTreeMap::new();
        for _ in 0..self.u8()? {
            let name = self.string()?;
            tally.insert(name, self.u32()?);
        }
        let mut queue = Vec::new();
        for _ in 0..self.u8()? {
            let mut offset = [0i32; 3];
            for v in &mut offset {
                *v = self.u32()? as i32;
            }
            let stage = self.u8()?;
            if !(1..=3).contains(&stage) {
                return Err("作物阶段无效".into());
            }
            queue.push((offset, stage));
        }
        let out = Outbox::decode_from(&mut self.0)?;
        Ok(Field {
            out,
            wait_ms,
            scan,
            tally,
            rings,
            complete,
            grow,
            queue,
        })
    }
}

pub(crate) fn decode_altar(bytes: &[u8]) -> Result<RiteAltar, String> {
    let mut r = Reader(bytes);
    if r.u8()? != VERSION {
        return Err("存档版本不符".into());
    }
    let len = r.u32()? as usize;
    let env = EnvAltar::from_bytes(r.take(len)?)?;
    let mut offerings = BTreeMap::new();
    for _ in 0..r.u8()? {
        let item = r.string()?;
        let n = r.u32()?;
        if n == 0 || offerings.insert(item, n).is_some() {
            return Err("供奉物无效".into());
        }
    }
    let launched = r.u32()?;
    let last = match r.u8()? {
        0 => None,
        1 => Some(r.string()?),
        _ => return Err("记录标记无效".into()),
    };
    let echo_wait_ms = u64::from_le_bytes(r.take(8)?.try_into().unwrap());
    let calm_left_ms = u64::from_le_bytes(r.take(8)?.try_into().unwrap());
    let calm_radius = r.u32()?;
    let field = r.field()?;
    if !r.0.is_empty() {
        return Err("存档有多余字节".into());
    }
    Ok(RiteAltar {
        env,
        offerings,
        launched,
        last,
        echo_wait_ms,
        calm_left_ms,
        calm_radius,
        field,
    })
}
