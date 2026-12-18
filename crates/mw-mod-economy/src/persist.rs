//! v1 原账本后追加独立的引导和收件仓扩展。旧记录没有扩展，按空任务簿恢复。
use crate::{actions::Pocket, EconomySystem};
use mw_economy::{BagId, Book, Issuer, Nav};
use mw_runtime::{Reader, Writer};
use std::collections::BTreeMap;
impl EconomySystem {
    pub(super) fn write_guidance(&self, w: &mut Writer) {
        if self.book == Book::default() && self.pockets.is_empty() {
            return;
        }
        w.u8(1)
            .bytes(&self.book.encode())
            .u32(self.pockets.len() as u32);
        for (id, p) in &self.pockets {
            w.u64(*id).bytes(&p.nav.encode()).u32(p.bags.len() as u32);
            for (t, n) in &p.bags {
                w.u8(*t).u64(*n);
            }
            w.u32(p.inbox.len() as u32);
            for (k, n) in &p.inbox {
                w.str(k).u32(*n);
            }
        }
    }
}
pub(super) fn read_guidance(
    d: &mut Reader<'_>,
    issuer: &Issuer,
) -> Result<(Book, BTreeMap<u64, Pocket>), String> {
    if d.is_empty() {
        return Ok(Default::default());
    }
    if d.u8()? != 1 {
        return Err("引导存档扩展版本不符".into());
    }
    let book = Book::decode(d.bytes()?).map_err(|e| e.to_string())?;
    let mut check = issuer.clone();
    let mut pockets = BTreeMap::new();
    for _ in 0..d.u32()? {
        let id = d.u64()?;
        if pockets.contains_key(&id) {
            return Err("重复收件仓".into());
        }
        let mut p = Pocket {
            nav: Nav::decode(d.bytes()?).map_err(|e| e.to_string())?,
            ..Default::default()
        };
        for _ in 0..d.u32()? {
            let tier = d.u8()?;
            let seq = d.u64()?;
            if !p.bags.insert((tier, seq))
                || !matches!(
                    check.open_once(
                        BagId {
                            player: id,
                            tier,
                            seq
                        },
                        true
                    ),
                    Ok((_, true))
                )
            {
                return Err("奖励袋记录不匹配".into());
            }
        }
        for _ in 0..d.u32()? {
            let key = d.str()?.to_string();
            let n = d.u32()?;
            if key.is_empty() || n == 0 || p.inbox.insert(key, n).is_some() {
                return Err("收件仓数据无效".into());
            }
        }
        pockets.insert(id, p);
    }
    Ok((book, pockets))
}
