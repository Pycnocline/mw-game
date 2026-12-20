//! 物品附加数据：改色、改名、封存件内容这类随单件物品走的信息。
//!
//! 堆本身仍是 `Copy`，只带一个很小的 [`DataId`]。内容放在注册表的侧表里，
//! 相同内容只存一份，所以比较句柄就等于比较内容：句柄不同的堆不会合并。
//! 存档写的是键名和字节，不写运行期句柄，读取时忽略不认识的键由调用方决定。

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};

use crate::item::{ItemRegistry, ItemStack};

/// 附加数据句柄，只在同一份注册表内有效。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DataId(pub u32);

/// 键名到字节块。键名由各功能自己起，建议带前缀，如 `bag.color`。
pub type ItemData = BTreeMap<String, Vec<u8>>;

#[derive(Debug, Default)]
pub(crate) struct DataTable {
    all: Vec<Arc<ItemData>>,
    by_value: HashMap<Arc<ItemData>, DataId>,
}

#[derive(Debug, Default)]
pub(crate) struct SharedTable(Mutex<DataTable>);

impl SharedTable {
    fn lock(&self) -> std::sync::MutexGuard<'_, DataTable> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl ItemRegistry {
    /// 登记一份附加数据。空表等于没有数据，返回 `None`。
    pub fn intern_data(&self, data: ItemData) -> Option<DataId> {
        if data.is_empty() {
            return None;
        }
        let mut t = self.data_table().lock();
        if let Some(&id) = t.by_value.get(&data) {
            return Some(id);
        }
        let id = DataId(t.all.len() as u32);
        let data = Arc::new(data);
        t.all.push(data.clone());
        t.by_value.insert(data, id);
        Some(id)
    }

    /// 取出句柄对应的数据。
    pub fn item_data(&self, id: DataId) -> Arc<ItemData> {
        self.data_table().lock().all[id.0 as usize].clone()
    }

    /// 持久化前检查句柄，拒绝未在本表登记的值。
    pub fn try_item_data(&self, id: DataId) -> Option<Arc<ItemData>> {
        self.data_table().lock().all.get(id.0 as usize).cloned()
    }

    /// 读一件物品的某个键。
    pub fn entry(&self, stack: ItemStack, key: &str) -> Option<Vec<u8>> {
        self.item_data(stack.data?).get(key).cloned()
    }

    /// 返回写入了该键的新堆，原堆不变。`None` 表示删除该键。
    pub fn with_entry(&self, stack: ItemStack, key: &str, value: Option<Vec<u8>>) -> ItemStack {
        let mut data = stack
            .data
            .map_or_else(ItemData::new, |d| (*self.item_data(d)).clone());
        match value {
            Some(v) => data.insert(key.to_string(), v),
            None => data.remove(key),
        };
        ItemStack {
            data: self.intern_data(data),
            ..stack
        }
    }
}
