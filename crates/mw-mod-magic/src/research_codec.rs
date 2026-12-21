//! 研究台的二进制存档：版本、样本（物品键加谐谱）、已解锁研究项。

use mw_magic::magic_essence_research_1::Research;
use mw_magic::{Spectrum, ESSENCE_COUNT};
use std::collections::{BTreeMap, BTreeSet};

const VERSION: u8 = 1;

fn put_str(out: &mut Vec<u8>, s: &str) {
    out.extend((s.len() as u16).to_le_bytes());
    out.extend(s.as_bytes());
}

pub(crate) fn encode_research(r: &Research) -> Vec<u8> {
    let mut out = vec![VERSION];
    out.extend((r.samples().len() as u32).to_le_bytes());
    for (item, spec) in r.samples() {
        put_str(&mut out, item);
        spec.0.iter().for_each(|n| out.extend(n.to_le_bytes()));
    }
    out.extend((r.unlocked().len() as u32).to_le_bytes());
    r.unlocked().iter().for_each(|id| put_str(&mut out, id));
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
    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn string(&mut self) -> Result<String, String> {
        let n = u16::from_le_bytes(self.take(2)?.try_into().unwrap());
        let s = std::str::from_utf8(self.take(usize::from(n))?).map_err(|_| "存档文本无效")?;
        if !mw_runtime::valid_id(s) {
            return Err("存档标识无效".into());
        }
        Ok(s.to_owned())
    }
}

/// 逐站研究台改团队研究之前的空集合：四字节的零条记录。非空的旧档归属不明，仍拒绝。
const OLD_EMPTY_STATIONS: [u8; 4] = [0; 4];

pub(crate) fn decode_research(bytes: &[u8]) -> Result<Research, String> {
    if bytes == OLD_EMPTY_STATIONS {
        return Ok(Research::restore(BTreeMap::new(), BTreeSet::new()));
    }
    let mut r = Reader(bytes);
    if r.take(1)?[0] != VERSION {
        return Err("存档版本不符".into());
    }
    let mut samples = BTreeMap::new();
    for _ in 0..r.u32()? {
        let item = r.string()?;
        let mut spec = Spectrum::default();
        for i in 0..ESSENCE_COUNT {
            spec.0[i] = r.u32()?;
        }
        if samples.insert(item, spec).is_some() {
            return Err("样本重复".into());
        }
    }
    let mut unlocked = BTreeSet::new();
    for _ in 0..r.u32()? {
        if !unlocked.insert(r.string()?) {
            return Err("研究项重复".into());
        }
    }
    if !r.0.is_empty() {
        return Err("存档有多余字节".into());
    }
    Ok(Research::restore(samples, unlocked))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_empty_station_set_from_before_team_research_loads() {
        let empty = decode_research(&[0; 4]).unwrap();
        assert!(empty.samples().is_empty() && empty.unlocked().is_empty());
        assert!(decode_research(&[1, 0, 0, 0]).is_err());
    }
}
