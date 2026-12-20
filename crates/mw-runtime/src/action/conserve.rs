//! 账本的通用核对：按物品键求和，并按白名单核对非守恒原因。

use super::{Ledger, Place, Reason, Reject, ResKey};
use std::collections::BTreeMap;

impl Ledger {
    /// 按物品键对全部行求和（含铸造与销毁行）。附加数据按键升序归一后比较。
    /// 用 `i128` 累加，行数再多也不会溢出。
    pub fn totals(&self) -> BTreeMap<ResKey, i128> {
        let mut sums: BTreeMap<ResKey, i128> = BTreeMap::new();
        for (key, _, delta) in &self.0 {
            *sums.entry(key.normalized()).or_default() += i128::from(*delta);
        }
        sums
    }

    /// 核对守恒：每个物品键所有行合计为 0；`Mint` 行不增、`Burn` 行不减；
    /// 出现的 `Reason` 都在 `allowed` 内。不满足返回 `Reject::Invalid`，账本本身不变。
    ///
    /// 容量与现有量的核对需要读视图，不在这里，由各域 `check` 与操作表负责。
    pub fn check_conservation(&self, allowed: &[Reason]) -> Result<(), Reject> {
        for (_, place, delta) in &self.0 {
            match *place {
                Place::Mint(r) if !allowed.contains(&r) => {
                    return Err(Reject::Invalid("铸造原因不在白名单内"))
                }
                Place::Burn(r) if !allowed.contains(&r) => {
                    return Err(Reject::Invalid("销毁原因不在白名单内"))
                }
                Place::Mint(_) if *delta > 0 => return Err(Reject::Invalid("铸造行方向错误")),
                Place::Burn(_) if *delta < 0 => return Err(Reject::Invalid("销毁行方向错误")),
                _ => {}
            }
        }
        if self.totals().values().any(|&sum| sum != 0) {
            return Err(Reject::Invalid("账本合计不为零"));
        }
        Ok(())
    }
}
