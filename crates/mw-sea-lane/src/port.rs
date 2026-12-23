//! 一座码头：发货堆场、到货堆场和岸桥。

use std::collections::BTreeMap;

/// 方块坐标。
pub type Pos = [mw_coord::Coord; 3];
/// 货物编号与件数，不含零件数的条目。
pub type Stock = BTreeMap<u32, u64>;

/// 发货、到货堆场各能放多少件（暂定）。
pub const YARD: u64 = 16_384;

/// 一座码头。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Port {
    /// 等着装船的货。
    pub outbound: Stock,
    /// 卸下来等人取的货。
    pub inbound: Stock,
    /// 岸桥台数，决定装卸快慢；没有岸桥就不装不卸。
    pub cranes: u32,
}

/// 一堆货的总件数。
pub(crate) fn total(stock: &Stock) -> u64 {
    stock.values().sum()
}

/// 往堆里加货。
pub(crate) fn put(stock: &mut Stock, item: u32, n: u64) {
    if n > 0 {
        *stock.entry(item).or_default() += n;
    }
}

/// 从堆里取至多 `n` 件，返回取到的件数。
pub(crate) fn take(stock: &mut Stock, item: u32, n: u64) -> u64 {
    let Some(have) = stock.get_mut(&item) else {
        return 0;
    };
    let got = n.min(*have);
    *have -= got;
    if *have == 0 {
        stock.remove(&item);
    }
    got
}
