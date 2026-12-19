//! 创造模式的破坏规则：左键瞬间破坏，不掉落、不消耗；手持武器不破坏。

use crate::dropped::Dropped;
use crate::survival::{Mode, Survival};
use mw_player::FrameInput;

/// 物品标识里带 `sword` 的算剑类武器：拿着它左键不是破坏方块。
pub fn is_weapon(key: &str) -> bool {
    key.contains("sword")
}

/// 按当前模式和手持物品补全本帧输入里与破坏有关的两项。
pub(crate) fn prepare(input: &mut FrameInput, survival: Option<&Survival<'_>>) {
    let Some(s) = survival else {
        return;
    };
    input.creative_break = s.mode == Mode::Creative;
    input.holds_weapon = s
        .inv
        .held()
        .is_some_and(|h| is_weapon(&s.items.get(h.item).key));
}

/// 创造模式拆掉机器不还物品，只留下要洒在地上的流体。
pub(crate) fn discard_items(drops: Vec<Dropped>) -> Vec<Dropped> {
    drops
        .into_iter()
        .filter_map(|mut d| {
            d.items.clear();
            (!d.fluids.is_empty()).then_some(d)
        })
        .collect()
}
