//! 机器还出的东西交给背包。

use crate::survival::Survival;
use mw_items::ItemStack;
use mw_machine::Dropped;

/// 机器还出的物品收进背包，放不下的留在返回值里。
pub(crate) fn take_drops(s: &mut Survival<'_>, drops: Vec<Dropped>) -> Vec<Dropped> {
    let mut left = Vec::new();
    for d in drops {
        let stacks = d
            .items
            .iter()
            .map(|&(item, n)| ItemStack::new(mw_items::ItemId(item), n));
        let rest: Vec<(u32, u32)> = s
            .give_all(stacks)
            .into_iter()
            .map(|st| (st.item.0, st.count))
            .collect();
        if !rest.is_empty() {
            left.push(Dropped {
                pos: d.pos,
                items: rest,
                // 流体洒在地上，不进背包，原样带回给调用方。
                fluids: d.fluids,
            });
        }
    }
    left
}
