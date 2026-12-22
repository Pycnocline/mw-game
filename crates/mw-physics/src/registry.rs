//! 物理注册表装配器：登记材质、方块材质绑定与配对覆盖，冻结时校验并仲裁冲突。
//!
//! 遵循决策 0011 第六节：无依赖关系的重复配对覆盖在冻结期直接报错，
//! 仅当后声明包在清单 `deps` 中显式依赖先声明包时才允许覆盖并记录来源变更。
use crate::registry_defaults::register_defaults;
use crate::registry_frozen::{OverrideRecord, PhysicsRegistry};
use crate::{MaterialDef, MaterialId, MaterialPairOverride, PhysicsError};
use std::collections::{BTreeMap, BTreeSet};

/// 物理公开数据契约与注册表接口版本号。
pub const PHYSICS_API_VERSION: u32 = 1;

/// 底座默认材质标识（缺失扩展材质时安全回退到此材质）。
pub const DEFAULT_MATERIAL_ID: &str = "base:plain";

/// 可变的物理注册表装配器，调用 [`Self::freeze`] 后变为只读 [`PhysicsRegistry`]。
#[derive(Clone, Debug, Default)]
pub struct PhysicsRegistryBuilder {
    materials: BTreeMap<MaterialId, MaterialDef>,
    block_materials: Vec<(String, MaterialId, String)>,
    pending_overrides: Vec<MaterialPairOverride>,
    pack_deps: BTreeMap<String, BTreeSet<String>>,
}

impl PhysicsRegistryBuilder {
    /// 创建空装配器。
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// 创建已载入底座默认材质与配对覆盖的装配器。
    #[must_use]
    pub fn with_defaults() -> Self {
        let mut b = Self::new();
        register_defaults(&mut b);
        b
    }

    /// 声明某玩法包清单中的显式前置依赖，用于配对覆盖冲突仲裁。
    pub fn with_pack_deps(
        &mut self,
        pack_id: impl Into<String>,
        deps: impl IntoIterator<Item = String>,
    ) -> &mut Self {
        self.pack_deps
            .entry(pack_id.into())
            .or_default()
            .extend(deps);
        self
    }

    /// 登记一种物理材质。重复键或非法参数立即返回错误。
    ///
    /// # Errors
    ///
    /// 标识无效、参数非有限或越界时返回 [`PhysicsError::InvalidValue`]；
    /// 标识重复时返回 [`PhysicsError::DuplicateMaterial`]。
    pub fn register_material(
        &mut self,
        id: MaterialId,
        def: MaterialDef,
        source_pack: impl Into<String>,
    ) -> Result<&mut Self, PhysicsError> {
        let id = MaterialId::new(id.0)?;
        validate_pack_id(&source_pack.into())?;
        def.validate()?;
        if self.materials.contains_key(&id) {
            return Err(PhysicsError::DuplicateMaterial(id.0));
        }
        self.materials.insert(id, def);
        Ok(self)
    }

    /// 登记方块名称到物理材质标识的绑定；引用存在性与冲突仲裁在 [`Self::freeze`] 执行。
    ///
    /// # Errors
    ///
    /// 方块名、材质标识或来源包无效时返回 [`PhysicsError::InvalidValue`]。
    pub fn register_block_material(
        &mut self,
        block_name: impl Into<String>,
        material_id: MaterialId,
        source_pack: impl Into<String>,
    ) -> Result<&mut Self, PhysicsError> {
        let block = block_name.into();
        if block.is_empty() || block.trim() != block {
            return Err(PhysicsError::InvalidValue(
                "方块名称不能为空或包含首尾空白".into(),
            ));
        }
        let mat = MaterialId::new(material_id.0)?;
        let pack = validate_pack_id(&source_pack.into())?;
        self.block_materials.push((block, mat, pack));
        Ok(self)
    }

    /// 登记一条材质配对覆盖条目；引用存在性与冲突仲裁在 [`Self::freeze`] 执行。
    ///
    /// # Errors
    ///
    /// 材质标识、来源包或有效参数无效时返回 [`PhysicsError::InvalidValue`]。
    pub fn register_pair_override(
        &mut self,
        entry: MaterialPairOverride,
    ) -> Result<&mut Self, PhysicsError> {
        MaterialId::new(entry.pair.0 .0.clone())?;
        MaterialId::new(entry.pair.1 .0.clone())?;
        validate_pack_id(&entry.source_pack)?;
        self.pending_overrides.push(entry.normalized()?);
        Ok(self)
    }

    /// 校验全部引用并执行冲突仲裁，返回冻结的只读注册表。
    ///
    /// # Errors
    ///
    /// 未知材质引用返回 [`PhysicsError::UnknownReference`]；无显式依赖的重复覆盖
    /// 返回 [`PhysicsError::ConflictingPairOverride`]。
    pub fn freeze(self) -> Result<PhysicsRegistry, PhysicsError> {
        let mut block_active: BTreeMap<String, (MaterialId, String)> = BTreeMap::new();
        for (block, mat_id, pack) in &self.block_materials {
            if !self.materials.contains_key(mat_id) {
                return Err(PhysicsError::UnknownReference(format!(
                    "方块 {block} 引用了未登记材质 {}",
                    mat_id.0
                )));
            }
            if let Some((prev_mat, prev_pack)) = block_active.get(block) {
                if !self.depends_on(pack, prev_pack) {
                    return Err(PhysicsError::ConflictingPairOverride {
                        a: block.clone(),
                        b: prev_mat.0.clone(),
                        first: prev_pack.clone(),
                        second: pack.clone(),
                    });
                }
            }
            block_active.insert(block.clone(), (mat_id.clone(), pack.clone()));
        }
        let mut active: BTreeMap<(MaterialId, MaterialId), MaterialPairOverride> = BTreeMap::new();
        let mut override_log = Vec::new();
        for entry in &self.pending_overrides {
            for id in [&entry.pair.0, &entry.pair.1] {
                if !self.materials.contains_key(id) {
                    return Err(PhysicsError::UnknownReference(id.0.clone()));
                }
            }
            if let Some(prev) = active.get(&entry.pair) {
                if !self.depends_on(&entry.source_pack, &prev.source_pack) {
                    return Err(PhysicsError::ConflictingPairOverride {
                        a: entry.pair.0 .0.clone(),
                        b: entry.pair.1 .0.clone(),
                        first: prev.source_pack.clone(),
                        second: entry.source_pack.clone(),
                    });
                }
                override_log.push(OverrideRecord {
                    pair: entry.pair.clone(),
                    replaced_pack: prev.source_pack.clone(),
                    active_pack: entry.source_pack.clone(),
                    previous: prev.effective,
                    effective: entry.effective,
                });
            }
            active.insert(entry.pair.clone(), entry.clone());
        }
        let block_materials = block_active.into_iter().map(|(k, (m, _))| (k, m)).collect();
        Ok(PhysicsRegistry::new(
            self.materials,
            block_materials,
            active.into_values().collect(),
            override_log,
        ))
    }

    fn depends_on(&self, pack: &str, target: &str) -> bool {
        if pack == target {
            return false;
        }
        let mut visited = BTreeSet::new();
        let mut stack = vec![pack];
        while let Some(cur) = stack.pop() {
            if !visited.insert(cur) {
                continue;
            }
            if let Some(deps) = self.pack_deps.get(cur) {
                if deps.contains(target) {
                    return true;
                }
                stack.extend(deps.iter().map(String::as_str));
            }
        }
        false
    }
}

fn validate_pack_id(pack: &str) -> Result<String, PhysicsError> {
    if pack.is_empty() || pack.trim() != pack {
        return Err(PhysicsError::InvalidValue(
            "来源包标识不能为空或包含首尾空白".into(),
        ));
    }
    Ok(pack.to_owned())
}
