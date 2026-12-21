//! 存档：物料账、计数器与在制合批。配方与台数由世界里的方块重建，不写入。

use mw_machine::{FluidId, ItemId};

use crate::group::{Cohort, GroupId};
use crate::ledger::{add, take, Res, Stock};
use crate::line::Line;

const VERSION: u8 = 1;

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (head, tail) = self.0.split_first_chunk::<N>()?;
        self.0 = tail;
        Some(*head)
    }

    fn u64(&mut self) -> Option<u64> {
        self.take().map(u64::from_le_bytes)
    }

    fn u32(&mut self) -> Option<u32> {
        self.take().map(u32::from_le_bytes)
    }

    fn pair(&mut self) -> Option<(Res, u64)> {
        let [kind] = self.take()?;
        let id = self.u32()?;
        let res = match kind {
            0 => Res::Item(id as ItemId),
            1 => Res::Fluid(id as FluidId),
            _ => return None,
        };
        Some((res, self.u64()?))
    }

    fn stock(&mut self) -> Option<Stock> {
        let mut out = Stock::new();
        for _ in 0..self.u32()? {
            let (res, n) = self.pair()?;
            add(&mut out, res, n);
        }
        Some(out)
    }
}

fn put_pairs<'a>(out: &mut Vec<u8>, pairs: impl ExactSizeIterator<Item = (&'a Res, &'a u64)>) {
    out.extend((pairs.len() as u32).to_le_bytes());
    for (res, n) in pairs {
        let (kind, id) = match *res {
            Res::Item(i) => (0, i),
            Res::Fluid(f) => (1, f),
        };
        out.push(kind);
        out.extend(id.to_le_bytes());
        out.extend(n.to_le_bytes());
    }
}

impl Line {
    /// 存档字节。
    pub fn save(&self) -> Vec<u8> {
        let mut out = vec![VERSION];
        for v in self.counters() {
            out.extend(v.to_le_bytes());
        }
        let l = &self.ledger;
        for stock in [&l.inbound, &l.stock, &l.reserved, &l.ready, &l.delivered] {
            put_pairs(&mut out, stock.iter());
        }
        out.extend((self.groups.len() as u32).to_le_bytes());
        for (id, group) in &self.groups {
            out.extend((id.model.len() as u32).to_le_bytes());
            out.extend(id.model.as_bytes());
            out.extend(id.recipe.to_le_bytes());
            out.extend((group.running.len() as u32).to_le_bytes());
            for c in &group.running {
                for v in [c.started, c.progress_ms, c.count] {
                    out.extend(v.to_le_bytes());
                }
                put_pairs(&mut out, c.outputs.iter().map(|(r, n)| (r, n)));
            }
        }
        out
    }

    /// 读回 [`Line::save`] 的字节。须先用 [`Line::add_device`] 装好设备：
    /// 找不到对应工位组的批次丢弃并释放预留。坏数据整体拒绝，原状态不变。
    pub fn restore(&mut self, bytes: &[u8]) -> Result<(), &'static str> {
        let mut next = self.clone();
        next.read(bytes).ok_or("整厂存档无效")?;
        *self = next;
        Ok(())
    }

    fn read(&mut self, bytes: &[u8]) -> Option<()> {
        let mut r = Reader(bytes);
        if r.take()? != [VERSION] {
            return None;
        }
        self.set_counters([r.u64()?, r.u64()?, r.u64()?, r.u64()?]);
        self.ledger.inbound = r.stock()?;
        self.ledger.stock = r.stock()?;
        self.ledger.reserved = r.stock()?;
        self.ledger.ready = r.stock()?;
        self.ledger.delivered = r.stock()?;
        for _ in 0..r.u32()? {
            let len = r.u32()? as usize;
            let (name, rest) = r.0.split_at_checked(len)?;
            r.0 = rest;
            let id = GroupId {
                model: String::from_utf8(name.to_vec()).ok()?,
                recipe: r.u32()?,
            };
            let mut running = Vec::new();
            for _ in 0..r.u32()? {
                let (started, progress_ms, count) = (r.u64()?, r.u64()?, r.u64()?);
                let mut outputs = Vec::new();
                for _ in 0..r.u32()? {
                    outputs.push(r.pair()?);
                }
                running.push(Cohort {
                    started,
                    progress_ms,
                    count,
                    outputs,
                });
            }
            match self.groups.get_mut(&id) {
                Some(group) => {
                    group.running = running;
                    group.trim(&mut self.ledger.stock, &mut self.ledger.reserved);
                }
                None => {
                    for c in running {
                        for (res, k) in c.outputs {
                            take(&mut self.ledger.reserved, res, k.saturating_mul(c.count));
                        }
                    }
                }
            }
        }
        r.0.is_empty().then_some(())
    }

    /// 厂房撤销时厂内全部实物：在途、库存、待发、已交付与在制批次的投料。
    pub fn dismantle(&self) -> Stock {
        let l = &self.ledger;
        let mut out = Stock::new();
        for stock in [&l.inbound, &l.stock, &l.ready, &l.delivered] {
            for (&res, &n) in stock {
                add(&mut out, res, n);
            }
        }
        for (_, group) in self.groups() {
            for (res, k) in group.inputs() {
                add(&mut out, res, k * group.busy());
            }
        }
        out
    }
}
