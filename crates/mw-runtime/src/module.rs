//! 模块装配、注册冻结和依赖排序。缺失的依赖须在世界启动前暴露。
mod manifest;
mod mismatch;
mod requirements;
mod saved_text;
mod sha256;
pub use manifest::*;
pub use mismatch::RequirementMismatch;
pub use requirements::*;
pub use saved_text::SAVED_PACKS_RECORD_KEY;

use crate::system::Node;
use crate::{RegistryBuilder, RegistryError, System, Wake, World};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// 创建世界时选择的调度参数。线程数不写入游戏状态。
#[derive(Clone, Copy, Debug)]
pub struct WorldConfig {
    /// 外层固定步长，单位是游戏毫秒。
    pub tick_ms: u32,
    /// 同时工作的线程数。单线程不创建线程池。
    pub threads: usize,
    /// 确定性规则使用的种子。
    pub seed: u64,
}

impl Default for WorldConfig {
    fn default() -> Self {
        Self {
            tick_ms: 50,
            threads: 1,
            seed: 0,
        }
    }
}

/// 装配失败时不产生半个世界。
#[derive(Debug, PartialEq, Eq)]
pub enum BuildError {
    /// 时间步长或并行预算不合法。
    InvalidConfig,
    /// 标识、版本或首次运行时间错误。
    Invalid(String),
    /// 重复的模块、系统或存档域。
    Duplicate(String),
    /// 前置模块或系统缺失。
    MissingAfter(String),
    /// 无法排序的模块或系统。
    Cycle(Vec<String>),
    /// 没有指定顺序的多个写入者。
    Conflict {
        /// 第一位写入者。
        a: &'static str,
        /// 第二位写入者。
        b: &'static str,
    },
    /// 标识冻结失败。
    Registry(RegistryError),
    /// 线程池创建失败。
    Pool(String),
    /// 重复的迁移步骤。
    Migration,
}

impl From<RegistryError> for BuildError {
    fn from(e: RegistryError) -> Self {
        Self::Registry(e)
    }
}

/// 模块只在建局时参与装配。运行中的可变状态由其系统持有。
pub trait Module: Send + Sync + 'static {
    /// 稳定的模块标识。
    fn id(&self) -> &'static str;
    /// 接口版本。
    fn version(&self) -> u32 {
        1
    }
    /// 必须先装配的模块标识。
    fn after(&self) -> &[&'static str] {
        &[]
    }
    /// 登记内容、系统、快照和存档域。
    fn build(&self, b: &mut Builder) -> Result<(), BuildError>;
}

/// 已选择的模块和可选共享工作线程池。
#[derive(Default)]
pub struct ModuleSet {
    guards: Vec<crate::joint::Guard>,
    pub(crate) joints: Vec<crate::joint::Joint>,
    modules: Vec<Box<dyn Module>>,
    disabled: BTreeSet<String>,
    pool: Option<Arc<rayon::ThreadPool>>,
    pack_plan: Option<PackPlan>,
}
impl ModuleSet {
    /// 在新命令落账前核对多个系统的已提交快照，重复交付仍直接返回原回执。
    pub fn guard(&mut self, guard: fn(&World, &crate::RawCmd) -> Result<(), String>) {
        self.guards.push(guard);
    }

    /// 创建空模块集。
    pub fn new() -> Self {
        Self::default()
    }
    /// 加入一个模块，构建时统一校验。
    pub fn add<M: Module>(&mut self, m: M) -> &mut Self {
        self.modules.push(Box::new(m));
        self
    }
    /// 在依赖解析前停用模块。需要它的其他模块会报告缺失依赖。
    pub fn disable(&mut self, id: &str) -> &mut Self {
        self.disabled.insert(id.into());
        self
    }
    /// 复用宿主的并行预算，避免模拟和区块任务各自占满处理器。
    pub fn pool(&mut self, pool: Arc<rayon::ThreadPool>) -> &mut Self {
        self.pool = Some(pool);
        self
    }
    /// 复用宿主的模拟线程池（不向外部暴露 `rayon` 类型）。
    pub fn sim_pool(&mut self, pool: crate::SimPool) -> &mut Self {
        self.pool = Some(pool.inner());
        self
    }
    /// 绑定已校验的玩法包装配计划：自动放行其命名空间，并在存档/读档时跟踪包版本。
    pub fn with_pack_plan(&mut self, plan: PackPlan) -> &mut Self {
        self.pack_plan = Some(plan);
        self
    }
    /// 使用固定排序装配独立世界。反复调用不会共享世界状态。
    pub fn build(&self, cfg: WorldConfig) -> Result<World, BuildError> {
        if cfg.threads == 0
            || cfg.tick_ms == 0
            || 1000 % cfg.tick_ms != 0
            || self
                .pool
                .as_ref()
                .is_some_and(|p| p.current_num_threads() != cfg.threads)
        {
            return Err(BuildError::InvalidConfig);
        }
        let mut registry = RegistryBuilder::default();
        if let Some(plan) = &self.pack_plan {
            registry.allow_plan(plan)?;
        }
        let mut pending = BTreeMap::new();
        for m in &self.modules {
            let id = m.id();
            if !registry.allows_id(id) || m.version() == 0 {
                return Err(BuildError::Invalid(id.into()));
            }
            if self.disabled.contains(id) {
                continue;
            }
            if pending.insert(id, m).is_some() {
                return Err(BuildError::Duplicate(id.into()));
            }
        }
        for m in pending.values() {
            for &required in m.after() {
                if !pending.contains_key(required) {
                    return Err(BuildError::MissingAfter(required.into()));
                }
            }
        }
        let mut b = Builder {
            cfg,
            nodes: BTreeMap::new(),
            registry,
            migrations: mw_migrate::Registry::new(),
            modules: BTreeMap::new(),
        };
        while !pending.is_empty() {
            let id = pending
                .iter()
                .find(|(_, m)| m.after().iter().all(|d| b.modules.contains_key(d)))
                .map(|(&id, _)| id)
                .ok_or_else(|| {
                    BuildError::Cycle(pending.keys().map(|s| s.to_string()).collect())
                })?;
            let m = pending.remove(id).unwrap();
            m.build(&mut b)?;
            b.modules.insert(id, m.version());
        }
        for joint in &self.joints {
            joint.validate(&mut b.nodes)?;
        }
        let mut world = World::new(b, self.pool.clone())?;
        world.joints.clone_from(&self.joints);
        world.guards.clone_from(&self.guards);
        world.pack_plan.clone_from(&self.pack_plan);
        Ok(world)
    }
}

/// 仅在装配期间开放的注册接口。
pub struct Builder {
    pub(crate) cfg: WorldConfig,
    pub(crate) nodes: BTreeMap<&'static str, Node>,
    pub(crate) registry: RegistryBuilder,
    pub(crate) migrations: mw_migrate::Registry,
    pub(crate) modules: BTreeMap<&'static str, u32>,
}

impl Builder {
    /// 创建世界时的种子。模块不得根据线程数改变规则。
    pub fn seed(&self) -> u64 {
        self.cfg.seed
    }
    /// 登记标识种类和外部内容。分片解析留在宿主侧。
    pub fn registry(&mut self) -> &mut RegistryBuilder {
        &mut self.registry
    }
    /// 登记一个有状态、可独立存读的系统。
    pub fn system<S: System>(&mut self, s: S) -> Result<(), BuildError> {
        let name = s.name();
        if !self.registry.allows_id(name) || s.version() == 0 {
            return Err(BuildError::Invalid(name.into()));
        }
        if self.nodes.contains_key(name) {
            return Err(BuildError::Duplicate(name.into()));
        }
        let due = match s.first_wake() {
            Wake::Idle => None,
            Wake::EveryTick => Some(self.cfg.tick_ms.into()),
            Wake::At(0) => return Err(BuildError::Invalid(name.into())),
            Wake::At(t) => Some(t),
        };
        self.nodes.insert(name, Node::new(s, due));
        Ok(())
    }
    /// 为某个系统的存档域登记单版本升级步骤。
    pub fn migration(
        &mut self,
        step: impl mw_migrate::Migration + 'static,
    ) -> Result<(), BuildError> {
        self.migrations
            .add(Box::new(step))
            .map_err(|_| BuildError::Migration)
    }
}
