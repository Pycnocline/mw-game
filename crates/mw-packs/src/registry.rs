//! 内容声明接口与按计划汇总的注册表。

use mw_items::{Catalog, DataError, ItemRegistry};
use mw_physics::{
    MaterialDef, MaterialId, MaterialPairOverride, PhysicsError, PhysicsRegistry,
    PhysicsRegistryBuilder,
};
use mw_runtime::{ActorSpec, PackManifest, PackPlan};
use mw_world::Registry;

/// 玩法包声明的静态物理内容（材质定义、方块材质绑定与配对覆盖）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PackPhysics {
    /// 本包新增的物理材质 `(标识, 参数)`。
    pub materials: Vec<(MaterialId, MaterialDef)>,
    /// 本包方块到物理材质标识的映射 `(方块名, 材质标识)`。
    pub block_materials: Vec<(String, MaterialId)>,
    /// 本包声明的材质配对覆盖条目；来源包为空时自动填入所属包标识。
    pub pair_overrides: Vec<MaterialPairOverride>,
}

/// 将单个玩法包的物理声明写入装配器。
///
/// # Errors
///
/// 重复材质、非法值或冲突覆盖时返回 [`PhysicsError`]。
pub fn apply_pack_physics(
    builder: &mut PhysicsRegistryBuilder,
    source_pack: &str,
    decl: PackPhysics,
) -> Result<(), PhysicsError> {
    for (id, def) in decl.materials {
        builder.register_material(id, def, source_pack)?;
    }
    for (block, mat_id) in decl.block_materials {
        builder.register_block_material(block, mat_id, source_pack)?;
    }
    for mut ov in decl.pair_overrides {
        if ov.source_pack.is_empty() {
            ov.source_pack = source_pack.to_owned();
        } else if ov.source_pack != source_pack {
            return Err(PhysicsError::InvalidValue(format!(
                "配对覆盖来源包 {:?} 与声明包 {:?} 不一致",
                ov.source_pack, source_pack
            )));
        }
        builder.register_pair_override(ov)?;
    }
    Ok(())
}

/// 玩法包向生物域登记的一种生物。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActorKind {
    /// 全局唯一的种类名，例如 `base:animal_dairy`。
    pub kind: &'static str,
    /// 碰撞占位、被动游走速度与卸载留存策略。
    pub spec: ActorSpec,
}

/// 方块登记的先后阶段。方块编号按登记顺序分配，旧存档依赖它，所以宿主按阶段依次调用，
/// 中间穿插的底座登记（门、床）由宿主自己做。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockStage {
    /// 底座门、床之前：机器与库网的主体方块。
    Foundation,
    /// 底座门、床之后、各玩法包之前：结构件（如窑炉）。
    Structures,
    /// 各玩法包的方块（农耕、畜牧、战斗）。[`PackContent::register_blocks`] 属于此阶段。
    Packs,
    /// 全部旧方块之后：机器壳、物流方块，旧编号不变。
    Tail,
}

/// 一个玩法包的静态内容声明。所有方法都不依赖宿主，默认什么都不带。
pub trait PackContent: Sync {
    /// 开新档时登记本包全部方块（重复登记会报错）。
    fn register_blocks(&self, _registry: &mut Registry) -> Result<(), String> {
        Ok(())
    }

    /// 按阶段登记方块。默认只在 [`BlockStage::Packs`] 转给 [`Self::register_blocks`]，
    /// 需要更早或更晚登记的包覆盖本方法。
    fn register_blocks_at(&self, stage: BlockStage, registry: &mut Registry) -> Result<(), String> {
        match stage {
            BlockStage::Packs => self.register_blocks(registry),
            _ => Ok(()),
        }
    }

    /// 读已有方块表时补登记缺少的方块，已有的保留原编号。返回新登记的个数。
    fn ensure_blocks(&self, _registry: &mut Registry) -> Result<usize, String> {
        Ok(0)
    }

    /// 在物品与配方目录构建前追加本包条目，旧编号不变。
    fn append_items(&self, _catalog: &mut Catalog) -> Result<(), DataError> {
        Ok(())
    }

    /// 接在全部包物品之后追加的条目。`known` 是此前全部条目建成的物品表，用来判断引用能否解析。
    fn append_late_items(
        &self,
        _catalog: &mut Catalog,
        _known: &ItemRegistry,
    ) -> Result<(), DataError> {
        Ok(())
    }

    /// 追加后续版本新增的方块，保留旧的尾部编号。
    fn finish_blocks(&self, _registry: &mut Registry) -> Result<(), String> {
        Ok(())
    }

    /// 追加后续版本新增的物品，保留旧的尾部编号。
    fn finish_items(&self, _catalog: &mut Catalog) -> Result<(), DataError> {
        Ok(())
    }

    /// 本包需要在生物域登记的种类。
    fn actor_kinds(&self) -> Vec<ActorKind> {
        Vec::new()
    }

    /// 本包声明的静态物理材质、方块绑定与配对覆盖；默认空声明。
    fn physics(&self) -> PackPhysics {
        PackPhysics::default()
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

    /// 新档开局时计划里的各包登记全部方块（[`BlockStage::Packs`] 阶段）。
    pub fn register_blocks(&self, plan: &PackPlan, registry: &mut Registry) -> Result<(), String> {
        self.register_blocks_at(plan, BlockStage::Packs, registry)
    }

    /// 计划里的各包在指定阶段登记方块，按注册顺序。
    pub fn register_blocks_at(
        &self,
        plan: &PackPlan,
        stage: BlockStage,
        registry: &mut Registry,
    ) -> Result<(), String> {
        for e in self.planned(plan) {
            e.content.register_blocks_at(stage, registry)?;
        }
        if stage == BlockStage::Tail {
            for e in self.planned(plan) {
                e.content.finish_blocks(registry)?;
            }
            #[cfg(feature = "machine")]
            crate::usable::mark_windows(registry)?;
        }
        Ok(())
    }

    /// 计划里的各包追加接在全部物品之后的条目。`known` 见 [`PackContent::append_late_items`]。
    pub fn append_late_items(
        &self,
        plan: &PackPlan,
        catalog: &mut Catalog,
        known: &ItemRegistry,
    ) -> Result<(), DataError> {
        for e in self.planned(plan) {
            e.content.append_late_items(catalog, known)?;
        }
        for e in self.planned(plan) {
            e.content.finish_items(catalog)?;
        }
        Ok(())
    }

    /// 计划里各包需要登记的生物种类，按注册顺序。
    pub fn actor_kinds(&self, plan: &PackPlan) -> Vec<ActorKind> {
        self.planned(plan)
            .flat_map(|e| e.content.actor_kinds())
            .collect()
    }

    /// 按装配计划汇总并冻结物理注册表（先载入底座默认材质，再按计划顺序合入各包声明）。
    ///
    /// 配对覆盖冲突仲裁以 [`PackPlan`] 中的清单 `deps` 为唯一依据：
    /// 无显式依赖关系的重复覆盖返回 [`PhysicsError::ConflictingPairOverride`]。
    ///
    /// # Errors
    ///
    /// 重复材质、未知引用、非有限值或无依赖配对覆盖冲突时返回 [`PhysicsError`]。
    pub fn build_physics_registry(&self, plan: &PackPlan) -> Result<PhysicsRegistry, PhysicsError> {
        let mut builder = PhysicsRegistryBuilder::with_defaults();
        for manifest in &plan.ordered {
            let deps = manifest.deps.iter().map(|d| d.id.to_owned());
            builder.with_pack_deps(manifest.id, deps);
        }
        for manifest in &plan.ordered {
            if let Some(entry) = self.get(manifest.id) {
                apply_pack_physics(&mut builder, manifest.id, entry.content.physics())?;
            }
        }
        builder.freeze()
    }
}

#[cfg(test)]
mod tests;
