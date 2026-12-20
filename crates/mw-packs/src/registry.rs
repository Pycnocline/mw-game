//! 内容声明接口与按计划汇总的注册表。

use mw_items::{Catalog, DataError};
use mw_runtime::{ActorSpec, PackManifest, PackPlan};
use mw_world::Registry;

/// 玩法包向生物域登记的一种生物。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActorKind {
    /// 全局唯一的种类名，例如 `base:animal_dairy`。
    pub kind: &'static str,
    /// 碰撞占位、被动游走速度与卸载留存策略。
    pub spec: ActorSpec,
}

/// 一个玩法包的静态内容声明。所有方法都不依赖宿主，默认什么都不带。
pub trait PackContent: Sync {
    /// 开新档时登记本包全部方块（重复登记会报错）。
    fn register_blocks(&self, _registry: &mut Registry) -> Result<(), String> {
        Ok(())
    }

    /// 读已有方块表时补登记缺少的方块，已有的保留原编号。返回新登记的个数。
    fn ensure_blocks(&self, _registry: &mut Registry) -> Result<usize, String> {
        Ok(0)
    }

    /// 在物品与配方目录构建前追加本包条目，旧编号不变。
    fn append_items(&self, _catalog: &mut Catalog) -> Result<(), DataError> {
        Ok(())
    }

    /// 本包需要在生物域登记的种类。
    fn actor_kinds(&self) -> Vec<ActorKind> {
        Vec::new()
    }
}

/// 只有清单、没有内容声明的包（内容仍由宿主自己登记，或本来就没有）。
#[allow(dead_code)]
pub(crate) struct NoContent;

impl PackContent for NoContent {}

/// 注册表中的一项：清单（决定是否装配、依赖与存档域）加内容声明。
#[derive(Clone, Copy)]
pub struct PackEntry {
    /// 静态清单，标识与存档里的包记录一致。
    pub manifest: PackManifest,
    /// 本包的内容声明。
    pub content: &'static dyn PackContent,
}

/// 按固定顺序排列的包注册表。顺序决定物品追加和生物登记顺序，只能在末尾添加。
#[derive(Clone, Default)]
pub struct PackRegistry {
    entries: Vec<PackEntry>,
}

impl PackRegistry {
    /// 以给定顺序构造注册表。
    pub fn new(entries: Vec<PackEntry>) -> Self {
        Self { entries }
    }

    /// 全部登记项。
    pub fn entries(&self) -> &[PackEntry] {
        &self.entries
    }

    /// 全部登记项的清单，用于依赖解析与握手核对。
    pub fn manifests(&self) -> Vec<PackManifest> {
        self.entries.iter().map(|e| e.manifest).collect()
    }

    /// 按清单标识查找。
    pub fn get(&self, id: &str) -> Option<&PackEntry> {
        self.entries.iter().find(|e| e.manifest.id == id)
    }

    /// 按“模块登记标识”（如 `base:block_power`）查找所属包的清单。
    /// 无窗口宿主按模块标识挑清单，由此取得，不再手抄映射。
    pub fn by_module(&self, module: &str) -> Option<PackManifest> {
        self.entries
            .iter()
            .map(|e| e.manifest)
            .find(|m| m.domains.contains(&module))
    }

    fn planned<'a>(&'a self, plan: &'a PackPlan) -> impl Iterator<Item = &'a PackEntry> {
        self.entries.iter().filter(|e| plan.contains(e.manifest.id))
    }

    /// 计划里的各包按注册顺序追加物品与配方。返回追加了几个包。
    pub fn append_items(&self, plan: &PackPlan, catalog: &mut Catalog) -> Result<usize, DataError> {
        let mut n = 0;
        for e in self.planned(plan) {
            e.content.append_items(catalog)?;
            n += 1;
        }
        Ok(n)
    }

    /// 计划里的各包向已有方块表补登记缺少的方块。返回新登记的总数。
    pub fn ensure_blocks(&self, plan: &PackPlan, registry: &mut Registry) -> Result<usize, String> {
        let mut n = 0;
        for e in self.planned(plan) {
            n += e.content.ensure_blocks(registry)?;
        }
        Ok(n)
    }

    /// 新档开局时计划里的各包登记全部方块。
    pub fn register_blocks(&self, plan: &PackPlan, registry: &mut Registry) -> Result<(), String> {
        for e in self.planned(plan) {
            e.content.register_blocks(registry)?;
        }
        Ok(())
    }

    /// 计划里各包需要登记的生物种类，按注册顺序。
    pub fn actor_kinds(&self, plan: &PackPlan) -> Vec<ActorKind> {
        self.planned(plan)
            .flat_map(|e| e.content.actor_kinds())
            .collect()
    }
}

#[cfg(test)]
mod tests;
