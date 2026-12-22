//! 整批结算：一批吞下多份配方，工时与功率仍按一份算。并行熔炉靠它一次熔几千到几十万件，
//! 推进开销与单件相同，不随数量增长。带流体的配方不并批。

use crate::machine::{Machine, Order};
use crate::ItemId;

impl Machine {
    /// 一批最多并成 `n` 份配方（至少 1）。只影响之后开工的批次。
    pub fn set_bulk(&mut self, n: u32) {
        self.bulk = n.max(1);
    }

    /// 当前一批最多并成几份配方。
    pub fn bulk(&self) -> u32 {
        self.bulk
    }

    /// 这一批实际并几份：受上限、订单余量、进料和出料空位限制；调用方已确认至少一份能开工。
    pub(crate) fn bulk_runs(&self, order: &Order) -> u32 {
        let recipe = &order.recipe;
        if self.bulk == 1 || recipe.fluids != Default::default() {
            return 1;
        }
        let fit = recipe
            .inputs
            .iter()
            .map(|&(item, k)| self.input.count(item) / k.max(1))
            .chain(
                recipe
                    .outputs
                    .iter()
                    .map(|&(item, k)| self.output.space(item) / k.max(1)),
            )
            .min()
            .unwrap_or(1);
        let left = u32::try_from(order.remaining).unwrap_or(u32::MAX);
        fit.min(self.bulk).min(left).max(1)
    }
}

/// 配方各项乘上份数。
pub(crate) fn scaled(items: &[(ItemId, u32)], runs: u32) -> Vec<(ItemId, u32)> {
    items
        .iter()
        .map(|&(item, k)| (item, k.saturating_mul(runs)))
        .collect()
}
