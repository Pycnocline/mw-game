//! 运行期物品堆与稳定物品键的互转。

use mw_items::{ItemRegistry, ItemStack};
use mw_runtime::action::ResKey;

/// 物品堆的稳定键，含完整附加数据，不含数量。
pub(crate) fn res_key(reg: &ItemRegistry, s: ItemStack) -> ResKey {
    let data = s
        .data
        .and_then(|d| reg.try_item_data(d))
        .map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
        .unwrap_or_default();
    ResKey::new(reg.get(s.item).key.clone(), data)
}
