//! 物料账：每件货只记在一处。

use std::collections::{BTreeMap, BTreeSet};

use mw_machine::{FluidId, ItemId};

/// 一种物料。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Res {
    /// 固体物品，按件。
    Item(ItemId),
    /// 流体，按毫升。
    Fluid(FluidId),
}

impl Res {
    /// 吞吐和缓冲都按件计；流体每这么多毫升抵一件。
    pub fn per_piece(self) -> u64 {
        match self {
            Res::Item(_) => 1,
            Res::Fluid(_) => 100,
        }
    }
}

/// 物料数量表，不保留零项。
pub type Stock = BTreeMap<Res, u64>;

pub(crate) fn add(stock: &mut Stock, res: Res, n: u64) {
    if n > 0 {
        *stock.entry(res).or_default() += n;
    }
}

pub(crate) fn take(stock: &mut Stock, res: Res, n: u64) {
    if let Some(have) = stock.get_mut(&res) {
        *have = have.saturating_sub(n);
        if *have == 0 {
            stock.remove(&res);
        }
    }
}

/// 一组出入口的合计吞吐。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Port {
    /// 每秒可通过的件数；流体按 [`Res::per_piece`] 折算。
    pub per_second: u64,
}

/// 整厂物料账。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ledger {
    /// 已交给入口、尚未进库。
    pub inbound: Stock,
    /// 库存。
    pub stock: Stock,
    /// 为在制批次预留的出库空间，不是实物。
    pub reserved: Stock,
    /// 已产出、等出口运走。
    pub ready: Stock,
    /// 出口累计交付、尚未被宿主取走。
    pub delivered: Stock,
}

/// 按吞吐把 `from` 里的货按物料顺序移到 `to`，跳过 `held` 里的。`credit` 以千分之一件计。
pub(crate) fn flow(
    from: &mut Stock,
    to: &mut Stock,
    port: Port,
    held: &BTreeSet<Res>,
    credit: &mut u64,
    ms: u64,
) {
    let next = |from: &Stock| {
        let mut free = from.iter().filter(|(res, _)| !held.contains(res));
        free.next().map(|(&res, &n)| (res, n))
    };
    if next(from).is_none() {
        *credit = 0;
        return;
    }
    *credit = credit.saturating_add(port.per_second.saturating_mul(ms));
    while let Some((res, have)) = next(from) {
        let cost = 1000 / res.per_piece();
        let n = have.min(*credit / cost);
        if n == 0 {
            break;
        }
        take(from, res, n);
        add(to, res, n);
        *credit -= n * cost;
    }
    if next(from).is_none() {
        *credit = 0;
    }
}
