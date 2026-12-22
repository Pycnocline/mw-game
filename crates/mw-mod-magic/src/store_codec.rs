//! 存储终端的二进制存档：版本、元件（档位加存量）、按批次的预留。

use crate::store::tier;
use mw_magic::magic_essence_network_storage::{Amounts, Cell, CellTier, Kind, Network};
use mw_magic::Essence;
use std::collections::BTreeMap;

const VERSION: u8 = 1;
const FREE: u8 = 255;

/// 谐质的命令名。
/// 谐质种类的命令名（游离谐是 `free`），页面与命令共用。
pub fn kind_key(k: Kind) -> &'static str {
    match k {
        Kind::Ess(e) => e.key(),
        Kind::Free => "free",
    }
}

/// 从命令名认谐质。
pub(crate) fn parse_kind(s: &str) -> Result<Kind, String> {
    if s == "free" {
        return Ok(Kind::Free);
    }
    Essence::from_key(s)
        .map(Kind::Ess)
        .ok_or_else(|| format!("未知谐质 {s}"))
}

pub(crate) fn kind_byte(k: Kind) -> u8 {
    match k {
        Kind::Ess(e) => Essence::ALL.iter().position(|x| *x == e).unwrap_or(0) as u8,
        Kind::Free => FREE,
    }
}

pub(crate) fn byte_kind(b: u8) -> Option<Kind> {
    if b == FREE {
        return Some(Kind::Free);
    }
    Essence::ALL.get(usize::from(b)).copied().map(Kind::Ess)
}

pub(crate) fn put_amounts(out: &mut Vec<u8>, a: &Amounts) {
    out.push(a.len() as u8);
    for (&k, &n) in a {
        out.push(kind_byte(k));
        out.extend(n.to_le_bytes());
    }
}

pub(crate) fn encode_net(net: &Network) -> Vec<u8> {
    let mut out = vec![VERSION, net.cells().len() as u8];
    for c in net.cells() {
        out.push(match c.tier() {
            CellTier::T1 => 1,
            CellTier::T2 => 2,
            CellTier::T3 => 3,
        });
        put_amounts(&mut out, c.amounts());
    }
    out.extend((net.reservations().len() as u16).to_le_bytes());
    for (batch, list) in net.reservations() {
        out.extend(batch.to_le_bytes());
        put_amounts(&mut out, list);
    }
    out
}

pub(crate) struct Reader<'a>(pub(crate) &'a [u8]);

impl Reader<'_> {
    pub(crate) fn take(&mut self, n: usize) -> Result<&[u8], String> {
        if self.0.len() < n {
            return Err("存档过短".into());
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Ok(a)
    }
    pub(crate) fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    pub(crate) fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    pub(crate) fn i32(&mut self) -> Result<i32, String> {
        Ok(i32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    pub(crate) fn amounts(&mut self) -> Result<Amounts, String> {
        let mut a = Amounts::new();
        for _ in 0..self.u8()? {
            let k = byte_kind(self.u8()?).ok_or("未知谐质编号")?;
            if a.insert(k, self.u32()?).is_some() {
                return Err("谐质重复".into());
            }
        }
        Ok(a)
    }
}

pub(crate) fn decode_net(bytes: &[u8]) -> Result<Network, String> {
    let mut r = Reader(bytes);
    if r.u8()? != VERSION {
        return Err("存档版本不符".into());
    }
    let mut cells = Vec::new();
    for _ in 0..r.u8()? {
        let t = tier(&r.u8()?.to_string())?;
        let held = r.amounts()?;
        cells.push(Cell::restore(t, held).ok_or("元件存量超出容量或种类数")?);
    }
    let n = u16::from_le_bytes(r.take(2)?.try_into().unwrap());
    let mut reserved = BTreeMap::new();
    for _ in 0..n {
        let batch = r.u32()?;
        if reserved.insert(batch, r.amounts()?).is_some() {
            return Err("批次号重复".into());
        }
    }
    if !r.0.is_empty() {
        return Err("存档有多余字节".into());
    }
    Network::restore(cells, reserved).ok_or_else(|| "预留超过存量".into())
}
