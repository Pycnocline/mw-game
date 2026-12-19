//! 玩法包扩展入口：允许宿主在纯沙盒之上装配空包或自定义包，并在运行期卸载。

use mw_items::{Catalog, DataError};
use mw_runtime::local::Interval;
use mw_runtime::{Stage, StateStore};
use mw_world::{Registry, World, WorldEvent};

/// 自定义玩法包模块在本地调度中的标识。
pub const PACKS_ID: &str = "base:packs";

/// 宿主可挂载到 [`crate::VoxelGame`] 的通用玩法包接口。所有钩子默认无副作用。
pub trait GameplayPack: Send + 'static {
    /// 包的稳定唯一标识，用于卸载与日志区分。
    fn id(&self) -> &'static str;

    /// 在方块注册表装配阶段追加本包方块。
    fn register_blocks(&self, _registry: &mut Registry) -> Result<(), String> {
        Ok(())
    }

    /// 在物品与配方目录构建前追加本包条目。
    fn register_items(&self, _catalog: &mut Catalog) -> Result<(), DataError> {
        Ok(())
    }

    /// 读档或时钟对齐时恢复本包自有域。
    fn load(&mut self, _now_ms: u64, _store: &mut dyn StateStore) -> Result<(), String> {
        Ok(())
    }

    /// 在指定调度阶段推进一帧，返回是否使状态视图失效。
    fn step(
        &mut self,
        _stage: Stage,
        _world: &mut World,
        _events: &[WorldEvent],
        _time: Interval,
    ) -> bool {
        false
    }

    /// 存档时写入本包自有域，返回失败的域和原因。
    fn save(&mut self, _store: &mut dyn StateStore) -> Vec<String> {
        Vec::new()
    }
}

/// 开局时要启用的内置玩法包开关与外部玩法包列表。
pub struct PackConfig {
    /// 是否启用工厂玩法包（编译期须开启 `factory` 特性）。
    pub enable_factory: bool,
    /// 是否启用库网玩法包（编译期须开启 `vault` 特性，且隐含工厂包材料）。
    pub enable_vault: bool,
    /// 宿主额外挂载的玩法包，按传入顺序执行。
    pub packs: Vec<Box<dyn GameplayPack>>,
}

// 默认特性下两个开关为 true，不能直接 derive Default。
#[allow(clippy::derivable_impls)]
impl Default for PackConfig {
    fn default() -> Self {
        Self {
            enable_factory: cfg!(feature = "factory"),
            enable_vault: cfg!(feature = "vault"),
            packs: Vec::new(),
        }
    }
}

impl PackConfig {
    /// 仅启用基础沙盒：关闭工厂与库网，也不挂载额外包。
    pub fn sandbox_only() -> Self {
        Self {
            enable_factory: false,
            enable_vault: false,
            packs: Vec::new(),
        }
    }

    /// 仅挂载给定的额外玩法包（关闭工厂与库网），便于验证空包或第三方包生命周期。
    pub fn with_packs(packs: Vec<Box<dyn GameplayPack>>) -> Self {
        Self {
            enable_factory: false,
            enable_vault: false,
            packs,
        }
    }
}
