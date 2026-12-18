//! 在冻结时按名称分配句柄。存档保留自己的名称表和编号，跨表必须按名称转换。

use std::collections::{BTreeMap, BTreeSet};

/// 在当前世界和当前种类内有效的稠密编号。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Handle(pub u32);

/// 登记、冻结或导入名称表失败的原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RegistryError {
    /// 标识不符合内容登记册的命名约定。
    InvalidId(String),
    /// 种类必须是小写字母开头的标识词。
    InvalidKind(String),
    /// 一个名称只能有一处定义，即使分属不同种类。
    DuplicateId {
        /// 冲突的完整名称。
        id: String,
        /// 两处定义的种类，同类重名时二者相同。
        kinds: (String, String),
    },
    /// 没有模块登记对应种类的条目，按名称排列。
    UnclaimedContent(Vec<String>),
    /// 句柄空间已耗尽。
    TooManyIds,
}

fn valid_word(key: &str) -> bool {
    key.starts_with(|c: char| c.is_ascii_lowercase())
        && key.split('_').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        })
}

/// 沿用内容登记册的规则。材料路径只用小写字母，基础路径还允许数字和分隔词的下划线。
pub fn valid_id(id: &str) -> bool {
    match id.split_once(':') {
        Some(("material", key)) => !key.is_empty() && key.bytes().all(|b| b.is_ascii_lowercase()),
        Some(("base", key)) => valid_word(key),
        _ => false,
    }
}

/// 按原始编号排列的名称及反查索引。旧表可以保留本次未启用的名称。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NameTable {
    names: Vec<String>,
    by_name: BTreeMap<String, Handle>,
}

impl NameTable {
    /// 按存档或方块注册表的原始编号顺序导入完整名称，保留编号零。
    pub fn from_names(names: Vec<String>) -> Result<Self, RegistryError> {
        let mut table = Self::default();
        for name in names {
            if !valid_id(&name) {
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

    fn push(&mut self, name: String) -> Result<(), RegistryError> {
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

/// 模块登记种类，内容提供方提交该种类下的名称，二者的先后次序不受限。
#[derive(Default)]
pub struct RegistryBuilder {
    kinds: BTreeSet<String>,
    entries: Vec<(String, String)>,
    shard_entries: Vec<(String, String)>,
}

impl RegistryBuilder {
    /// 声明模块可处理的种类，重复声明无副作用，非法种类在冻结时报告。
    pub fn kind(&mut self, kind: &str) {
        self.kinds.insert(kind.to_owned());
    }

    /// 提交一批名称。非法名称会拒绝整批，重复定义和未认领条目在冻结时统一检查。
    pub fn ids(
        &mut self,
        kind: &str,
        ids: impl IntoIterator<Item = String>,
    ) -> Result<(), RegistryError> {
        if !valid_word(kind) {
            return Err(RegistryError::InvalidKind(kind.to_owned()));
        }
        let before = self.entries.len();
        for id in ids {
            if !valid_id(&id) {
                self.entries.truncate(before);
                return Err(RegistryError::InvalidId(id));
            }
            self.entries.push((id, kind.to_owned()));
        }
        Ok(())
    }

    /// 分片提供的后备名称。冻结前不假定宿主与接线模块的装配次序。
    /// 内建同名同类定义优先。两个分片重名、两份内建定义及跨类冲突依旧报错。
    pub fn shard_id(&mut self, kind: &str, id: &str) -> Result<(), RegistryError> {
        if !valid_word(kind) {
            return Err(RegistryError::InvalidKind(kind.to_owned()));
        }
        if !valid_id(id) {
            return Err(RegistryError::InvalidId(id.to_owned()));
        }
        self.shard_entries.push((id.to_owned(), kind.to_owned()));
        Ok(())
    }

    /// 按名称、种类排序，检查全局唯一性，在每个种类内从零编号。
    pub fn freeze(mut self) -> Result<Registry, RegistryError> {
        let mut tables = BTreeMap::new();
        for kind in self.kinds {
            if !valid_word(&kind) {
                return Err(RegistryError::InvalidKind(kind));
            }
            tables.insert(kind, NameTable::default());
        }
        self.shard_entries.sort_unstable();
        for pair in self.shard_entries.windows(2) {
            if pair[0].0 == pair[1].0 {
                return Err(RegistryError::DuplicateId {
                    id: pair[0].0.clone(),
                    kinds: (pair[0].1.clone(), pair[1].1.clone()),
                });
            }
        }
        self.entries.sort_unstable();
        self.shard_entries
            .retain(|entry| self.entries.binary_search(entry).is_err());
        self.entries.append(&mut self.shard_entries);
        self.entries.sort_unstable();
        for pair in self.entries.windows(2) {
            if pair[0].0 == pair[1].0 {
                return Err(RegistryError::DuplicateId {
                    id: pair[0].0.clone(),
                    kinds: (pair[0].1.clone(), pair[1].1.clone()),
                });
            }
        }
        let mut unclaimed = Vec::new();
        for (id, kind) in self.entries {
            match tables.get_mut(&kind) {
                Some(table) => table.push(id)?,
                None => unclaimed.push(id),
            }
        }
        if !unclaimed.is_empty() {
            return Err(RegistryError::UnclaimedContent(unclaimed));
        }
        Ok(Registry { tables })
    }
}

/// 冻结后只读的分类注册表。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Registry {
    tables: BTreeMap<String, NameTable>,
}

impl Registry {
    /// 按种类名称升序访问各表，包含已登记但尚无条目的种类。
    pub fn tables(&self) -> impl Iterator<Item = (&str, &NameTable)> {
        self.tables.iter().map(|(k, v)| (k.as_str(), v))
    }

    /// 查询某个种类的名称表。
    pub fn names(&self, kind: &str) -> Option<&NameTable> {
        self.tables.get(kind)
    }

    /// 把稳定名称转换为当前世界的运行时句柄。
    pub fn handle(&self, kind: &str, id: &str) -> Option<Handle> {
        self.names(kind)?.handle(id)
    }
}
