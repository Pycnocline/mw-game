//! 在冻结时按名称分配句柄。存档保留自己的名称表和编号，跨表必须按名称转换。

mod name_table;
pub use name_table::NameTable;

use crate::PackPlan;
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
    /// 声明的自定义命名空间不符合 `[a-z][a-z0-9_]*`。
    InvalidNamespace(String),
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

pub(super) fn valid_word(key: &str) -> bool {
    key.starts_with(|c: char| c.is_ascii_lowercase())
        && key.split('_').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        })
}

pub(super) fn valid_ns(ns: &str) -> bool {
    let b = ns.as_bytes();
    b.first().is_some_and(u8::is_ascii_lowercase)
        && b[1..]
            .iter()
            .all(|&c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
}

/// 沿用内容登记册的规则，仅放行内建的 `base:` 与 `material:` 命名空间。
pub fn valid_id(id: &str) -> bool {
    valid_id_with_namespaces(id, &[])
}

/// 校验内容标识，除内建 `base:` 与 `material:` 外额外放行 `extra_ns` 中的合法命名空间。
pub fn valid_id_with_namespaces(id: &str, extra_ns: &[&str]) -> bool {
    match id.split_once(':') {
        Some(("material", key)) => !key.is_empty() && key.bytes().all(|b| b.is_ascii_lowercase()),
        Some(("base", key)) => valid_word(key),
        Some((ns, key)) => valid_ns(ns) && extra_ns.contains(&ns) && valid_word(key),
        None => false,
    }
}

pub(super) fn valid_persisted_id(id: &str) -> bool {
    match id.split_once(':') {
        Some(("material", key)) => !key.is_empty() && key.bytes().all(|b| b.is_ascii_lowercase()),
        Some((ns, key)) => valid_ns(ns) && valid_word(key),
        None => false,
    }
}

/// 模块登记种类，内容提供方提交该种类下的名称，二者的先后次序不受限。
#[derive(Default)]
pub struct RegistryBuilder {
    kinds: BTreeSet<String>,
    allowed_ns: BTreeSet<String>,
    entries: Vec<(String, String)>,
    shard_entries: Vec<(String, String)>,
}

impl RegistryBuilder {
    /// 声明允许登记的玩法包自定义命名空间，重复声明无副作用。
    pub fn allow_namespace(&mut self, ns: &str) -> Result<(), RegistryError> {
        if !valid_ns(ns) {
            return Err(RegistryError::InvalidNamespace(ns.to_owned()));
        }
        self.allowed_ns.insert(ns.to_owned());
        Ok(())
    }

    /// 一次性登记玩法包装配计划中全部包声明的命名空间。
    pub fn allow_plan(&mut self, plan: &PackPlan) -> Result<(), RegistryError> {
        for pack in &plan.ordered {
            for &ns in pack.namespaces {
                self.allow_namespace(ns)?;
            }
        }
        Ok(())
    }

    /// 判断标识是否满足内建或当前已声明的命名空间规则。
    pub(crate) fn allows_id(&self, id: &str) -> bool {
        match id.split_once(':') {
            Some(("material", key)) => {
                !key.is_empty() && key.bytes().all(|b| b.is_ascii_lowercase())
            }
            Some(("base", key)) => valid_word(key),
            Some((ns, key)) => self.allowed_ns.contains(ns) && valid_word(key),
            None => false,
        }
    }

    /// 声明模块可处理的种类，重复声明无副作用，非法种类在冻结时报告。
    pub fn kind(&mut self, kind: &str) {
        self.kinds.insert(kind.to_owned());
    }

    /// 提交一批名称。非法名称或未声明的自定义命名空间会拒绝整批。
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
            if !self.allows_id(&id) {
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
        if !self.allows_id(id) {
            return Err(RegistryError::InvalidId(id.to_owned()));
        }
        self.shard_entries.push((id.to_owned(), kind.to_owned()));
        Ok(())
    }

    /// 按名称、种类排序，检查命名空间与全局唯一性，在每个种类内从零编号。
    pub fn freeze(mut self) -> Result<Registry, RegistryError> {
        let mut tables = BTreeMap::new();
        for kind in &self.kinds {
            if !valid_word(kind) {
                return Err(RegistryError::InvalidKind(kind.clone()));
            }
            tables.insert(kind.clone(), NameTable::default());
        }
        for (id, _) in self.entries.iter().chain(&self.shard_entries) {
            if !self.allows_id(id) {
                return Err(RegistryError::InvalidId(id.clone()));
            }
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
