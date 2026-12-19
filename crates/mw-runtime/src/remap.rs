//! 存档名称表与当前注册表之间的转换与合并。
use crate::registry::{Handle, NameTable, Registry, RegistryError};
use std::collections::BTreeMap;

/// 存档名称表与当前注册表之间的双向编号转换。存档编号只增不改，运行期句柄随装配变化，
/// 所以模块持久化编号时通过它在“存档槽位”与“运行期句柄”之间转换。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NameRemap {
    to_runtime: BTreeMap<String, Vec<Option<Handle>>>,
    to_slot: BTreeMap<String, Vec<Option<Handle>>>,
}

impl NameRemap {
    /// 以存档表（含已停用条目）和当前注册表建立转换。
    pub fn build(persisted: &BTreeMap<String, NameTable>, current: &Registry) -> Self {
        let mut out = Self::default();
        for (kind, saved) in persisted {
            if let Some(cur) = current.names(kind) {
                out.to_runtime.insert(kind.clone(), saved.remap_to(cur));
                out.to_slot.insert(kind.clone(), cur.remap_to(saved));
            } else {
                out.to_runtime
                    .insert(kind.clone(), vec![None; saved.names().len()]);
            }
        }
        out
    }

    /// 存档槽位对应的当前运行期句柄。旧名称本次未装配时为 `None`，不会映为零号条目。
    pub fn runtime(&self, kind: &str, slot: u32) -> Option<Handle> {
        self.to_runtime.get(kind)?.get(slot as usize).copied()?
    }

    /// 运行期句柄对应的存档槽位。保存时用它写出稳定编号。
    pub fn slot(&self, kind: &str, runtime: Handle) -> Option<u32> {
        let slot = self.to_slot.get(kind)?.get(runtime.0 as usize).copied()??;
        Some(slot.0)
    }

    /// 存档里本次没有装配的条目（种类，名称），读档后可据此报错或提示。
    pub fn missing(&self, persisted: &BTreeMap<String, NameTable>) -> Vec<(String, String)> {
        let mut out = Vec::new();
        for (kind, slots) in &self.to_runtime {
            for (slot, mapped) in slots.iter().enumerate() {
                if mapped.is_none() {
                    if let Some(name) = persisted.get(kind).and_then(|t| t.names().get(slot)) {
                        out.push((kind.clone(), name.clone()));
                    }
                }
            }
        }
        out
    }
}

impl Registry {
    /// 把存档表与当前注册表合并：旧编号原样保留（含已停用条目），新名称只追加到尾部。
    pub fn merge_into(
        &self,
        persisted: &BTreeMap<String, NameTable>,
    ) -> Result<BTreeMap<String, NameTable>, RegistryError> {
        let mut out = persisted.clone();
        for (kind, table) in self.tables() {
            out.entry(kind.to_owned()).or_default().extend_from(table)?;
        }
        Ok(out)
    }
}
