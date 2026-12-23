//! 存档里的方块名称表。方块编号只在注册表的一次登记顺序下有意义，
//! 存档因此写“编号对应的名称”，读档时按名称换成当前注册表的编号。
//! 这样增删方块、调整登记顺序或换一组扩展都不会让旧存档的方块错位。

use std::collections::HashMap;

use crate::block::{BlockId, BlockRegistry, AIR};

/// 改过名的方块：旧存档里的名称换成现在的名称。火把从前只有一种、立在地上。
const RENAMED: &[(&str, &str)] = &[("base:torch", "base:torch_floor")];

/// 存档时的编号到名称的表，下标就是存档里的编号。
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct NameTable {
    names: Vec<String>,
}

impl NameTable {
    /// 记下当前注册表里全部方块的名称。
    pub fn from_registry(registry: &dyn BlockRegistry) -> Self {
        let names = (0..registry.len() as u32)
            .map(|i| {
                registry
                    .def(BlockId(i))
                    .map_or_else(String::new, |d| d.name.clone())
            })
            .collect();
        Self { names }
    }

    /// 读档用：直接用存档里读出的名称列表。
    pub fn from_names(names: Vec<String>) -> Self {
        Self { names }
    }

    /// 各编号对应的名称，下标即存档编号。
    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// 生成把存档编号换成 `registry` 当前编号的对照。名称在当前注册表里找不到的，
    /// 换成空气并记入 [`IdRemap::missing`]，由调用方决定提示还是拒绝读档。
    pub fn remap_to(&self, registry: &dyn BlockRegistry) -> IdRemap {
        let mut missing = Vec::new();
        let mut cache: HashMap<&str, BlockId> = HashMap::new();
        let map = self
            .names
            .iter()
            .enumerate()
            .map(|(i, name)| {
                if i == 0 {
                    return AIR;
                }
                match cache
                    .get(name.as_str())
                    .copied()
                    .or_else(|| registry.lookup(name))
                    .or_else(|| {
                        let (_, now) = RENAMED.iter().find(|(old, _)| old == name)?;
                        registry.lookup(now)
                    }) {
                    Some(id) => {
                        cache.insert(name, id);
                        id
                    }
                    None => {
                        missing.push(name.clone());
                        AIR
                    }
                }
            })
            .collect();
        IdRemap { map, missing }
    }
}

/// 存档编号到当前编号的对照。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IdRemap {
    map: Vec<BlockId>,
    missing: Vec<String>,
}

impl IdRemap {
    /// 换算一个存档编号。超出存档名称表的编号按空气处理。
    pub fn apply(&self, id: BlockId) -> BlockId {
        self.map.get(id.0 as usize).copied().unwrap_or(AIR)
    }

    /// 这个存档编号能不能换成当前的方块。换不成的 [`Self::apply`] 给空气。
    pub fn knows(&self, id: BlockId) -> bool {
        id == AIR || self.apply(id) != AIR
    }

    /// 当前注册表里找不到的名称。
    pub fn missing(&self) -> &[String] {
        &self.missing
    }

    /// 每个编号都原样不变，读档时可以跳过换算。
    pub fn is_identity(&self) -> bool {
        self.missing.is_empty() && self.map.iter().enumerate().all(|(i, b)| b.0 as usize == i)
    }
}
