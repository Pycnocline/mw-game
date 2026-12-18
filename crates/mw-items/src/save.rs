use serde::{Deserialize, Serialize};

use crate::inventory::Inventory;
use crate::item::{DataError, ItemRegistry, ItemStack};

const VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
struct SlotData {
    item: String,
    count: u32,
}

#[derive(Serialize, Deserialize)]
struct InventoryData {
    version: u32,
    slots: Vec<Option<SlotData>>,
}

/// 存档只写物品字符串标识，不写运行期编号。
pub fn to_json(reg: &ItemRegistry, inv: &Inventory) -> String {
    let slots = inv
        .slots()
        .iter()
        .map(|s| {
            s.map(|s| SlotData {
                item: reg.get(s.item).key.clone(),
                count: s.count,
            })
        })
        .collect();
    serde_json::to_string(&InventoryData {
        version: VERSION,
        slots,
    })
    .expect("背包可序列化")
}

/// 未知物品或超过堆叠上限的格视为存档损坏，整体拒绝，避免悄悄丢物品。
pub fn from_json(reg: &ItemRegistry, text: &str) -> Result<Inventory, DataError> {
    let data: InventoryData = serde_json::from_str(text)?;
    if data.version != VERSION {
        return Err(DataError(format!("不支持的背包存档版本 {}", data.version)));
    }
    let mut inv = Inventory::new(data.slots.len());
    for (i, slot) in data.slots.into_iter().enumerate() {
        let Some(s) = slot else { continue };
        let id = reg
            .id(&s.item)
            .ok_or_else(|| DataError(format!("存档含未知物品 {}", s.item)))?;
        if s.count == 0 || s.count > reg.max_stack(id) {
            return Err(DataError(format!("格 {i} 的数量 {} 不合法", s.count)));
        }
        inv.set(i, Some(ItemStack::new(id, s.count)));
    }
    Ok(inv)
}
