//! 按原始编号排列的名称表及反查索引。旧表可保留本次未启用的玩法包条目。

use super::{valid_id, valid_id_with_namespaces, valid_persisted_id, Handle, RegistryError};
use std::collections::BTreeMap;

/// 按原始编号排列的名称及反查索引。旧表可以保留本次未启用的名称。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NameTable {
    names: Vec<String>,
    by_name: BTreeMap<String, Handle>,
}

impl NameTable {
    /// 按存档或方块注册表的原始编号顺序导入完整名称，保留编号零。
    pub fn from_names(names: Vec<String>) -> Result<Self, RegistryError> {
        Self::build_with(names, valid_id)
    }

    /// 导入允许额外命名空间的完整名称表，保留编号零。
    pub fn from_names_with_namespaces(
        names: Vec<String>,
        extra_ns: &[&str],
    ) -> Result<Self, RegistryError> {
        Self::build_with(names, |name| valid_id_with_namespaces(name, extra_ns))
    }

    /// 导入持久化元数据中的名称表，放行格式合法的休眠包命名空间条目。
    pub(crate) fn from_persisted(names: Vec<String>) -> Result<Self, RegistryError> {
        Self::build_with(names, valid_persisted_id)
    }

    fn build_with(names: Vec<String>, check: impl Fn(&str) -> bool) -> Result<Self, RegistryError> {
        let mut table = Self::default();
        for name in names {
            if !check(&name) {
                return Err(RegistryError::InvalidId(name));
            }
            if table.by_name.contains_key(&name) {
                return Err(RegistryError::DuplicateId {
                    id: name,
                    kinds: ("name_table".into(), "name_table".into()),
                });
            }
            table.push(name)?;
        }
        Ok(table)
    }

    /// 按物品编号顺序导入物品键。已有完整名称原样使用，短键补基础命名空间。
    /// 组合多个注册表时，同一内容只选择一个种类登记，其余表通过名称转换编号。
    pub fn from_item_keys<'a>(
        keys: impl IntoIterator<Item = &'a str>,
    ) -> Result<Self, RegistryError> {
        let names = keys.into_iter().map(|key| {
            if key.contains(':') {
                key.to_owned()
            } else {
                format!("base:{key}")
            }
        });
        Self::from_names(names.collect())
    }

    pub(super) fn push(&mut self, name: String) -> Result<(), RegistryError> {
        let id = u32::try_from(self.names.len()).map_err(|_| RegistryError::TooManyIds)?;
        self.by_name.insert(name.clone(), Handle(id));
        self.names.push(name);
        Ok(())
    }

    /// 按原编号排列的名称列表，可直接交给存档编码器。
    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// 编号对应的稳定名称。越界编号没有名称。
    pub fn name(&self, handle: Handle) -> Option<&str> {
        self.names.get(handle.0 as usize).map(String::as_str)
    }

    /// 名称对应的本表编号。
    pub fn handle(&self, id: &str) -> Option<Handle> {
        self.by_name.get(id).copied()
    }

    /// 按本表编号生成到目标表的映射，目标缺少的名称映为 `None`，避免误用零号条目。
    pub fn remap_to(&self, target: &Self) -> Vec<Option<Handle>> {
        self.names.iter().map(|id| target.handle(id)).collect()
    }

    /// 把新名称追加到存档表尾部。旧编号和暂时停用的条目保持原样。
    pub fn extend_from(&mut self, current: &Self) -> Result<(), RegistryError> {
        for id in &current.names {
            if !self.by_name.contains_key(id) {
                self.push(id.clone())?;
            }
        }
        Ok(())
    }
}
