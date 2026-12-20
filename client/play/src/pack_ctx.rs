//! 玩法包扩展点借用的宿主上下文与交互结果定义。

use crate::actor_host::ActorHost;
use crate::dropped::Dropped;
use crate::survival::{Bindings, Mode};
use glam::Vec3;
use mw_items::{ItemRegistry, ItemStack, PlayerInv};
use mw_vitals::DamageSource;
use mw_world::environment::{EnvironmentView, WeatherRegistry};
use mw_world::{BlockPos, Registry, World};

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
    pub player_pos: Vec3,
    pub player_eye: Vec3,
    pub seed: i64,
    pub now_ms: u64,
}

impl PackContext<'_> {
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

    /// 追加一条面向玩家的简短提示。
    pub fn notice(&mut self, text: impl Into<String>) {
        self.notices.push(text.into());
    }
}
