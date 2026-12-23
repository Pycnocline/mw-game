//! 玩法包扩展入口：允许宿主在纯沙盒之上装配空包或自定义包，并在运行期卸载。

use crate::look_extra::LookLine;
use crate::pack_ctx::{InteractionOutcome, PackContext, PackEvent};
use glam::IVec3;
use mw_items::{Catalog, DataError, ItemRegistry};
use mw_runtime::local::Interval;
use mw_runtime::{ActorSpec, Stage, StateStore};
use mw_world::{BlockId, BlockPos, Registry, World, WorldEvent};

/// 自定义玩法包模块在本地调度中的标识。
pub const PACKS_ID: &str = "base:packs";

/// 玩法包向底座登记的生物种类描述（不含 GPU 类型）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActorTypeReg {
    /// 全局唯一的生物种类名称，例如 `base:animal_dairy`。
    pub kind: &'static str,
    /// 碰撞占位、被动游走速度与卸载留存策略。
    pub spec: ActorSpec,
    /// 用于绘制占位盒子的方块名称（缺省回退底座默认方块）。
    pub tile_block: &'static str,
}

/// 宿主可挂载到 [`crate::VoxelGame`] 的通用玩法包接口。所有钩子默认无副作用。
pub trait GameplayPack: Send + 'static {
    /// 包的稳定唯一标识，用于卸载与日志区分。
    fn id(&self) -> &'static str;

    /// 可选：返回静态清单以纳入确定性依赖排序、存档包记录与联机核对。
    fn manifest(&self) -> Option<mw_runtime::PackManifest> {
        None
    }

    /// 在方块注册表装配阶段追加本包方块。
    fn register_blocks(&self, _registry: &mut Registry) -> Result<(), String> {
        Ok(())
    }

    /// 在物品与配方目录构建前追加本包条目。
    fn register_items(&self, _catalog: &mut Catalog) -> Result<(), DataError> {
        Ok(())
    }

    /// 在生物种类注册表冻结前声明本包新增的生物种类。
    fn register_actors(&self) -> Vec<ActorTypeReg> {
        Vec::new()
    }

    /// 可选：声明本包新增的物理材质、方块材质绑定与配对覆盖。
    fn physics(&self) -> mw_packs::PackPhysics {
        mw_packs::PackPhysics::default()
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

    /// 使用宿主上下文推进一帧，可读写生物台账、掉落、提示与玩家伤害队列。
    fn step_ctx(
        &mut self,
        _ctx: &mut PackContext<'_>,
        _events: &[WorldEvent],
        _time: Interval,
    ) -> bool {
        false
    }

    /// 收到其他包经 [`PackContext::emit`] 发出的通知；默认忽略。
    fn on_event(&mut self, _event: &PackEvent, _ctx: &mut PackContext<'_>) {}

    /// 玩家右键使用方块时的回退钩子。
    fn on_use_block(
        &mut self,
        _pos: BlockPos,
        _normal: IVec3,
        _ctx: &mut PackContext<'_>,
    ) -> InteractionOutcome {
        InteractionOutcome::Ignored
    }

    /// 玩家破坏方块后的回退钩子；返回已处理时跳过默认方块掉落。
    fn on_break_block(
        &mut self,
        _pos: BlockPos,
        _block: BlockId,
        _ctx: &mut PackContext<'_>,
    ) -> InteractionOutcome {
        InteractionOutcome::Ignored
    }

    /// 玩家左键命中生物（且生物比方块更近）时的钩子。
    fn on_attack_actor(
        &mut self,
        _actor_id: u64,
        _ctx: &mut PackContext<'_>,
    ) -> InteractionOutcome {
        InteractionOutcome::Ignored
    }

    /// 玩家右键命中生物（且生物比方块更近）时的钩子。
    fn on_use_actor(&mut self, _actor_id: u64, _ctx: &mut PackContext<'_>) -> InteractionOutcome {
        InteractionOutcome::Ignored
    }

    /// 准星看着方块时的只读附加信息行。
    fn look_block(
        &self,
        _pos: BlockPos,
        _block_id: &str,
        _world: &World,
        _registry: &Registry,
        _items: &ItemRegistry,
    ) -> Vec<LookLine> {
        Vec::new()
    }

    /// 这只生物是不是倒下了，画面据此让它趴着。
    fn actor_down(&self, _actor_id: u64, _now_ms: u64) -> bool {
        false
    }

    /// 准星看着生物时的只读附加信息行。
    fn look_actor(
        &self,
        _actor_id: u64,
        _kind_name: &str,
        _world: &World,
        _items: &ItemRegistry,
    ) -> Vec<LookLine> {
        Vec::new()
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
    /// 是否启用农耕玩法包（编译期须开启 `farm` 特性）。
    pub enable_farm: bool,
    /// 是否启用畜牧玩法包（编译期须开启 `husbandry` 特性）。
    pub enable_husbandry: bool,
    /// 是否启用战斗玩法包（编译期须开启 `combat` 特性）。
    pub enable_combat: bool,
    /// 是否在清单里带上路标包。路标没有单机玩法包实例（桌面叠加界面直接持有路标域），
    /// 这个开关只让包清单与服务端一致，联机握手要求清单逐项相同。
    pub enable_waypoints: bool,
    /// 是否在清单里带上领地包。领地没有单机玩法包实例（桌面叠加界面直接持有领地域），
    /// 这个开关只让包清单与服务端一致，联机握手要求清单逐项相同。
    pub enable_claims: bool,
    /// 宿主额外挂载的玩法包。有清单的按依赖计划执行，无清单的随后按传入顺序执行。
    pub packs: Vec<Box<dyn GameplayPack>>,
}

// 默认特性下内置开关为 true，不能直接 derive Default。
#[allow(clippy::derivable_impls)]
impl Default for PackConfig {
    fn default() -> Self {
        Self {
            enable_factory: cfg!(feature = "factory"),
            enable_vault: cfg!(feature = "vault"),
            enable_farm: cfg!(feature = "farm"),
            enable_husbandry: cfg!(feature = "husbandry"),
            enable_combat: cfg!(feature = "combat"),
            enable_waypoints: true,
            enable_claims: true,
            packs: Vec::new(),
        }
    }
}

impl PackConfig {
    /// 开着的内置开关对应的包标识（工厂开关对应八个包）。
    /// 开关到包标识的映射只在这里写一次，清单和实例装配都从它出发。
    pub fn enabled_ids(&self) -> Vec<&'static str> {
        let mut ids = Vec::new();
        if self.enable_factory {
            // 工厂开关带八个包：五个接线包，加上终局与魔法（分片物品与占位方块）和方块状态。
            ids.extend([
                "blocks",
                "endgame",
                "fluidfield",
                "logistics",
                "machine",
                "magic",
                "power",
                "structure",
            ]);
        }
        if self.enable_vault {
            ids.push("vault");
        }
        if self.enable_farm {
            ids.push("farm");
        }
        if self.enable_husbandry {
            ids.push("husbandry");
        }
        if self.enable_combat {
            // 战斗开关带经济包：精英奖励袋由它开出。
            ids.extend(["combat", "economy"]);
        }
        if self.enable_waypoints {
            ids.push("waypoints");
        }
        if self.enable_claims {
            ids.push("claims");
        }
        ids
    }

    /// 按显式开关构造配置，不挂载额外玩法包。
    pub fn from_flags(
        enable_factory: bool,
        enable_vault: bool,
        enable_farm: bool,
        enable_husbandry: bool,
        enable_combat: bool,
    ) -> Self {
        Self {
            enable_factory,
            enable_vault,
            enable_farm,
            enable_husbandry,
            enable_combat,
            enable_waypoints: false,
            enable_claims: false,
            packs: Vec::new(),
        }
    }

    /// 仅启用基础沙盒：关闭全部内置玩法包，也不挂载额外包。
    pub fn sandbox_only() -> Self {
        Self {
            enable_factory: false,
            enable_vault: false,
            enable_farm: false,
            enable_husbandry: false,
            enable_combat: false,
            enable_waypoints: false,
            enable_claims: false,
            packs: Vec::new(),
        }
    }

    /// 仅挂载给定的额外玩法包（关闭内置开关），便于验证空包或第三方包生命周期。
    pub fn with_packs(packs: Vec<Box<dyn GameplayPack>>) -> Self {
        Self {
            enable_factory: false,
            enable_vault: false,
            enable_farm: false,
            enable_husbandry: false,
            enable_combat: false,
            enable_waypoints: false,
            enable_claims: false,
            packs,
        }
    }
}
