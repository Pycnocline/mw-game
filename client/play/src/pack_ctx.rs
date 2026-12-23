//! 玩法包扩展点借用的宿主上下文与交互结果定义。

use crate::actor_host::ActorHost;
use crate::dropped::Dropped;
use crate::survival::{Bindings, Mode};
use glam::DVec3;
use mw_items::{ItemRegistry, ItemStack, PlayerInv};
use mw_vitals::DamageSource;
use mw_world::environment::{EnvironmentView, WeatherRegistry};
use mw_world::{BlockId, BlockPos, Registry, World};

/// 玩法包之间的单向通知：发出方不依赖接收方，接收方按需忽略。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PackEvent {
    /// 精英敌怪被玩家击倒。`pos` 为倒下位置的方块坐标，`dist` 为离基地的水平距离（格）。
    EliteKilled {
        /// 生物编号。
        actor_id: u64,
        /// 精英词缀数。
        affixes: u32,
        /// 倒下的方块位置。
        pos: BlockPos,
        /// 离基地的水平距离（格）。
        dist: u32,
    },
    /// 宿主发出：生物被冲击波扫到，由管着它生命的包扣血并施加击退冲量。
    Blasted {
        /// 生物编号。
        actor_id: u64,
        /// 伤害点数，0 表示只被推开。
        damage: u32,
        /// 冲击波推开方向（未归一化，复用 `mw_mod_blast::Hit::push`）。
        push: [i32; 3],
        /// 冲击波到达强度（复用 `mw_mod_blast::Hit::force`）。
        force: u16,
    },
    /// 宿主发出：本机玩家死后复活了。
    PlayerRevived,
    /// 宿主发出：信号线给一座警报器通了或断了信号。
    SirenSignal {
        /// 警报器的方块位置。
        pos: BlockPos,
        /// 是否有信号。
        on: bool,
    },
}

/// 玩法包处理方块或生物交互后的结果。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InteractionOutcome {
    /// 未处理该交互，继续交给后续包或底座默认路径。
    #[default]
    Ignored,
    /// 已处理该交互并抑制底座默认兜底。
    Handled,
    /// 已处理并完全消耗该交互，停止向后续包派发。
    Consumed,
}

impl InteractionOutcome {
    /// 是否已由玩法包接管。
    pub const fn is_handled(self) -> bool {
        !matches!(self, Self::Ignored)
    }

    /// 是否停止继续向后续玩法包派发。
    pub const fn stops(self) -> bool {
        matches!(self, Self::Consumed)
    }
}

/// 玩法包在帧推进或交互回调中借用的宿主上下文。
pub struct PackContext<'a> {
    pub world: &'a mut World,
    pub registry: &'a Registry,
    pub bindings: &'a Bindings,
    pub items: &'a ItemRegistry,
    pub inv: Option<&'a mut PlayerInv>,
    pub mode: Mode,
    pub actors: ActorHost<'a>,
    pub drops: &'a mut Vec<Dropped>,
    pub notices: &'a mut Vec<String>,
    pub pending_damage: &'a mut Vec<(DamageSource, u32)>,
    pub env: &'a EnvironmentView,
    /// 与当前环境共用的天气表，供长区间追赶时查询自然天气。
    pub weather: &'a WeatherRegistry,
    pub player_pos: DVec3,
    pub player_eye: DVec3,
    /// 当前帧玩家是否处于疾跑状态，供近战击退加成使用。
    pub player_sprinting: bool,
    pub seed: i64,
    pub now_ms: u64,
    /// 不刷敌怪的区域：中心格与半径。
    pub quiet: &'a [([i32; 3], u32)],
    /// 本次派发结束后广播给全部玩法包的事件。
    pub events: &'a mut Vec<PackEvent>,
    /// 地形域修订与待发记录；玩法包通过 [`Self::commit_block`] 等入口写格子。
    #[cfg_attr(not(feature = "factory"), allow(dead_code))]
    pub(crate) terrain: &'a mut mw_mod_terrain::TerrainState,
    /// 当前帧的有效模拟距离范围；`None` 表示不限制。
    pub sim_range: Option<&'a mw_world::sim_range::SimRange>,
}

impl PackContext<'_> {
    /// 经地形域提交单格方块写入并推进所在区块修订；未加载或被宿主拒绝时返回 `false`。
    #[cfg_attr(not(feature = "factory"), allow(dead_code))]
    pub(crate) fn commit_block(&mut self, pos: BlockPos, block: BlockId) -> bool {
        !self.commit_blocks(&[(pos, block)]).is_empty()
    }

    /// 经地形域成批提交方块写入，每个被触及的区块修订只加一。
    #[cfg_attr(not(feature = "factory"), allow(dead_code))]
    pub(crate) fn commit_blocks(&mut self, sets: &[(BlockPos, BlockId)]) -> Vec<[i32; 3]> {
        crate::actions::commit_terrain_checked(
            self.world,
            self.registry,
            self.terrain,
            sets,
            self.now_ms,
        )
        .0
    }

    /// 查询当前主手物品堆（若有背包且非空）。
    pub fn held_item(&self) -> Option<ItemStack> {
        self.inv.as_ref().and_then(|inv| inv.held())
    }

    /// 查询当前主手物品的键名（例如 `wooden_hoe`）。
    pub fn held_key(&self) -> Option<&str> {
        let held = self.held_item()?;
        Some(self.items.get(held.item).key.as_str())
    }

    /// 在生存模式下消耗主手格 `count` 件物品；创造模式不扣，返回是否成功。
    pub fn consume_held(&mut self, count: u32) -> bool {
        if self.mode == Mode::Creative {
            return true;
        }
        let Some(inv) = self.inv.as_deref_mut() else {
            return false;
        };
        inv.inv.take_from(inv.selected, count).is_some()
    }

    /// 在指定方块坐标处生成物品掉落；未注册该物品键时返回 `false`。
    pub fn drop_by_key(&mut self, pos: BlockPos, item_key: &str, count: u32) -> bool {
        if count == 0 {
            return true;
        }
        let Some(id) = self.items.id(item_key) else {
            return false;
        };
        self.drops.push(Dropped {
            pos,
            items: vec![(id.0, count)],
            fluids: Vec::new(),
        });
        true
    }

    /// 向玩家排入一条来自玩法包的伤害结算。
    pub fn damage_player(&mut self, source: DamageSource, amount: u32) {
        if amount > 0 {
            self.pending_damage.push((source, amount));
        }
    }

    /// 发出一条跨包通知，派发结束后由 `GameplayPack::on_event` 收到。
    pub fn emit(&mut self, event: PackEvent) {
        self.events.push(event);
    }

    /// 追加一条面向玩家的简短提示。
    pub fn notice(&mut self, text: impl Into<String>) {
        self.notices.push(text.into());
    }
}
