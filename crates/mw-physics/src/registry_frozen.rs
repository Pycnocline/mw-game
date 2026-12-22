//! 冻结后只读的物理注册表：运行期禁止增删材质或改写配对规则表。
use crate::contact::resolve_material_pair;
use crate::registry::{DEFAULT_MATERIAL_ID, PHYSICS_API_VERSION};
use crate::registry_defaults::PLAIN_MATERIAL;
use crate::{canonical_pair, MaterialDef, MaterialId, MaterialPairOverride, PhysicsError};
use std::collections::BTreeMap;

/// 材质配对覆盖的来源变更记录（用于冻结日志与审计追溯）。
#[derive(Clone, Debug, PartialEq)]
pub struct OverrideRecord {
    /// 规范化后的材质对 `(a, b)`（`a <= b`）。
    pub pair: (MaterialId, MaterialId),
    /// 被替代的先前声明包标识。
    pub replaced_pack: String,
    /// 当前生效的新声明包标识。
    pub active_pack: String,
    /// 被替代的材质配对参数。
    pub previous: MaterialDef,
    /// 当前生效的材质配对参数。
    pub effective: MaterialDef,
}

/// 冻结后只读的物理注册表，运行期禁止增删材质或改写规则表。
#[derive(Clone, Debug, PartialEq)]
pub struct PhysicsRegistry {
    materials: BTreeMap<MaterialId, MaterialDef>,
    block_materials: BTreeMap<String, MaterialId>,
    overrides: Vec<MaterialPairOverride>,
    override_log: Vec<OverrideRecord>,
}

impl PhysicsRegistry {
    /// 由装配器在完成校验与冲突仲裁后构造冻结实例。
    pub(crate) fn new(
        materials: BTreeMap<MaterialId, MaterialDef>,
        block_materials: BTreeMap<String, MaterialId>,
        overrides: Vec<MaterialPairOverride>,
        override_log: Vec<OverrideRecord>,
    ) -> Self {
        Self {
            materials,
            block_materials,
            overrides,
            override_log,
        }
    }

    /// 返回仅包含底座默认材质与配对覆盖的冻结注册表。
    #[must_use]
    pub fn with_defaults() -> Self {
        crate::registry::PhysicsRegistryBuilder::with_defaults()
            .freeze()
            .expect("底座默认物理材质必定合法")
    }

    /// 返回公开接口契约版本号。
    #[must_use]
    pub const fn api_version(&self) -> u32 {
        PHYSICS_API_VERSION
    }

    /// 按材质标识查询材质定义。
    #[must_use]
    pub fn material(&self, id: &MaterialId) -> Option<MaterialDef> {
        self.materials.get(id).copied()
    }

    /// 按材质标识查询定义；缺失时安全回退到底座默认材质（`base:plain`）。
    #[must_use]
    pub fn material_or_default(&self, id: &MaterialId) -> MaterialDef {
        self.materials
            .get(id)
            .copied()
            .or_else(|| {
                self.materials
                    .get(&MaterialId(DEFAULT_MATERIAL_ID.to_owned()))
                    .copied()
            })
            .unwrap_or(PLAIN_MATERIAL)
    }

    /// 查询方块名绑定的物理材质标识。
    #[must_use]
    pub fn block_material(&self, block_name: &str) -> Option<&MaterialId> {
        self.block_materials.get(block_name)
    }

    /// 查询方块名绑定的物理材质标识；未绑定时回退至 `base:plain`。
    #[must_use]
    pub fn block_material_or_default(&self, block_name: &str) -> MaterialId {
        self.block_materials
            .get(block_name)
            .cloned()
            .unwrap_or_else(|| MaterialId(DEFAULT_MATERIAL_ID.to_owned()))
    }

    /// 按升序遍历全部已登记材质。
    pub fn materials(&self) -> impl Iterator<Item = (&MaterialId, &MaterialDef)> {
        self.materials.iter()
    }

    /// 按升序遍历全部方块材质绑定。
    pub fn block_materials(&self) -> impl Iterator<Item = (&str, &MaterialId)> {
        self.block_materials.iter().map(|(k, v)| (k.as_str(), v))
    }

    /// 返回当前生效的全部配对覆盖条目（已按规范化对升序排列）。
    #[must_use]
    pub fn overrides(&self) -> &[MaterialPairOverride] {
        &self.overrides
    }

    /// 返回冻结期经显式依赖放行的覆盖来源变更记录。
    #[must_use]
    pub fn override_log(&self) -> &[OverrideRecord] {
        &self.override_log
    }

    /// 解析两种材质的有效配对参数；缺失材质回退至底座默认材质。
    ///
    /// # Errors
    ///
    /// 命中覆盖条目参数非法时返回 [`PhysicsError::InvalidValue`]。
    pub fn resolve_pair(
        &self,
        a: &MaterialId,
        b: &MaterialId,
    ) -> Result<MaterialDef, PhysicsError> {
        let a_def = self.material_or_default(a);
        let b_def = self.material_or_default(b);
        resolve_material_pair(a, a_def, b, b_def, &self.overrides)
    }

    /// 严格解析两种材质的有效配对参数；任一材质未登记时报错。
    ///
    /// # Errors
    ///
    /// 材质未登记时返回 [`PhysicsError::UnknownReference`]。
    pub fn resolve_pair_strict(
        &self,
        a: &MaterialId,
        b: &MaterialId,
    ) -> Result<MaterialDef, PhysicsError> {
        let a_def = self
            .material(a)
            .ok_or_else(|| PhysicsError::UnknownReference(a.0.clone()))?;
        let b_def = self
            .material(b)
            .ok_or_else(|| PhysicsError::UnknownReference(b.0.clone()))?;
        resolve_material_pair(a, a_def, b, b_def, &self.overrides)
    }

    /// 按规范化键查询直接命中的配对覆盖条目。
    #[must_use]
    pub fn pair_override(&self, a: &MaterialId, b: &MaterialId) -> Option<&MaterialPairOverride> {
        let key = canonical_pair(a.clone(), b.clone());
        self.overrides.iter().find(|entry| entry.pair == key)
    }
}
