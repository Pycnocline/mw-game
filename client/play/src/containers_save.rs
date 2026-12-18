//! 用游戏物品表指定堆叠上限，并从本地会话加载容器。
use crate::containers::Containers;
use crate::saving::Saving;
use mw_items::ItemRegistry;
use mw_world::BlockRegistry;
/// 新建并读档。每格上限取物品表里最大的堆叠。
pub(crate) fn open(
    registry: &dyn BlockRegistry,
    items: &ItemRegistry,
    saving: Option<&Saving>,
) -> Containers {
    let limit = (0..items.len() as u32)
        .map(|i| items.max_stack(mw_items::ItemId(i)))
        .max()
        .unwrap_or(64);
    let mut c = Containers::new(registry, limit);
    if let Some(s) = saving {
        for problem in s.with_store(|store| c.load_state(store)) {
            eprintln!("存档里的箱子读不出：{problem}");
        }
    }
    c
}
