//! 注谐台的二进制存档：版本、档位、供料零头、谐罐、进行中的注谐（需求与已缺部分）。

use crate::table::{tank_for, InfusionTable, Run};
use crate::table_craft::Bench;
use mw_magic::magic_infusion_interface::Feeder;
use mw_magic::{Essence, Infusion, Spectrum, ESSENCE_COUNT};

const VERSION: u8 = 2;
const NONE: u8 = 255;

/// `谐质=数量,…` 文本，按谐质编号升序，零量不列。
pub(crate) fn essence_list(s: &Spectrum) -> String {
    Essence::ALL
        .iter()
        .filter(|e| s[**e] > 0)
        .map(|e| format!("{}={}", e.key(), s[*e]))
        .collect::<Vec<_>>()
        .join(",")
}

fn put_spectrum(out: &mut Vec<u8>, s: &Spectrum) {
    for n in s.0 {
        out.extend(n.to_le_bytes());
    }
}

pub(crate) fn encode_table(t: &InfusionTable) -> Vec<u8> {
    let mut out = vec![VERSION, t.tier];
    out.extend(t.feeder.carry_milli().to_le_bytes());
    match t.tank.content() {
        Some((e, n)) => {
            out.push(Essence::ALL.iter().position(|x| *x == e).unwrap_or(0) as u8);
            out.extend(n.to_le_bytes());
        }
        None => out.push(NONE),
    }
    match &t.run {
        Some(r) => {
            out.push(1);
            put_spectrum(&mut out, &r.need);
            put_spectrum(&mut out, &r.inf.missing());
        }
        None => out.push(0),
    }
    t.bench.encode_into(&mut out);
    out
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
    fn spectrum(&mut self) -> Result<Spectrum, String> {
        let mut s = Spectrum::default();
        for i in 0..ESSENCE_COUNT {
            s.0[i] = self.u32()?;
        }
        Ok(s)
    }
}

pub(crate) fn decode_table(bytes: &[u8]) -> Result<InfusionTable, String> {
    let mut r = Reader(bytes);
    if r.u8()? != VERSION {
        return Err("存档版本不符".into());
    }
    let tier = r.u8()?;
    let carry = u64::from_le_bytes(r.take(8)?.try_into().unwrap());
    let feeder = Feeder::restore(tier, carry).ok_or("供料器存档无效")?;
    let mut tank = tank_for(tier);
    let kind = r.u8()?;
    if kind != NONE {
        let e = Essence::ALL
            .get(usize::from(kind))
            .copied()
            .ok_or("未知谐质编号")?;
        let n = r.u32()?;
        if n == 0 || tank.fill(e, n) != 0 {
            return Err("谐罐存量无效".into());
        }
    }
    let run = match r.u8()? {
        0 => None,
        1 => {
            let need = r.spectrum()?;
            let missing = r.spectrum()?;
            let mut taken = need;
            for (a, b) in taken.0.iter_mut().zip(missing.0) {
                *a = a.checked_sub(b).ok_or("缺口超过需求")?;
            }
            let mut inf = Infusion::new(need);
            inf.pull(&mut taken);
            Some(Run { need, inf })
        }
        _ => return Err("进行标记无效".into()),
    };
    let bench = Bench::decode(std::mem::take(&mut r.0))?;
    Ok(InfusionTable {
        tier,
        tank,
        feeder,
        run,
        bench,
    })
}
