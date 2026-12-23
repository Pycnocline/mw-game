//! 饥饿与进食：把饮食域的饱腹条接到玩家上。
//!
//! 规则（强度预设、下降节奏、饱腹为 0 的影响）都在 `mw-diet`，状态由饮食域持有；
//! 这里负责“玩家做了什么”：右键长按手里的食物累计进食时间，吃满经 `run_life` 的 `Eat`
//! 扣一件并加饱腹，饱腹随游戏时间的下降由每帧的 `Tick` 一并推进，饱腹为 0 时停止自然回复
//! （严格强度还不能疾跑）。创造模式不消耗。任何强度下都不扣生命值。

use crate::game::VoxelGame;
use crate::survival::{Mode, Survival};
use mw_diet::{DietRules, Intensity, Preset};
use mw_items::ItemId;
pub use mw_mod_diet::{level_key, level_of};
use mw_mod_diet::{Nutrition, Op as DietOp};
use mw_player::FrameInput;

/// 吃一件食物要按住右键的毫秒数。
pub const EAT_MS: u32 = 1600;

/// 给界面画饱腹条用的快照。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HungerView {
    pub bar: u8,
    pub max: u8,
    /// 隐藏饱和度（毫点，`0..=20_000`）。
    pub saturation: u32,
    /// 饱和度耗尽且正在消耗或饱食偏低时，界面图标轻微抖动提示。
    pub shaking: bool,
    /// 正在吃时的进度，0..=1。
    pub eating: f32,
    pub intensity: Intensity,
}

pub(crate) struct HungerHost {
    eating_ms: u32,
    eating_item: Option<ItemId>,
}

impl HungerHost {
    pub fn new() -> Self {
        Self {
            eating_ms: 0,
            eating_item: None,
        }
    }

    /// 取消进食进度。
    pub(crate) fn reset_eating(&mut self) {
        self.eating_ms = 0;
        self.eating_item = None;
    }

    /// 联机用：手持食物 `item` 按住右键又过了 `ms` 毫秒。吃满 [`EAT_MS`] 返回真并清零，换食物从头计。
    pub(crate) fn hold(&mut self, item: ItemId, ms: u32) -> bool {
        if self.eating_item != Some(item) {
            self.reset_eating();
            self.eating_item = Some(item);
        }
        self.eating_ms = self.eating_ms.saturating_add(ms);
        let done = self.eating_ms >= EAT_MS;
        if done {
            self.reset_eating();
        }
        done
    }
}

impl VoxelGame {
    fn preset(&self) -> Preset {
        self.life.dom.player_diet().level().preset()
    }

    /// 每帧一次，在玩家移动之前：处理进食、按饱腹限制疾跑。饱腹随时间下降在 `tick_life` 里推进。
    pub(crate) fn tick_hunger(
        &mut self,
        input: &mut FrameInput,
        survival: Option<&mut Survival<'_>>,
        ms: u32,
    ) {
        let now = self.dim.simulation.now_ms();
        let preset = self.preset();
        let Some(s) = survival.filter(|s| s.mode == Mode::Survival) else {
            self.life.hunger.reset_eating();
            self.life
                .dom
                .diet
                .set_creative(crate::actions::LOCAL_PLAYER, true);
            let bar = self.life.dom.player_diet().bar();
            if preset.bar_max.is_some_and(|m| bar < m) {
                let _ = self.life.dom.diet_op(DietOp::Refill, now);
            }
            return;
        };
        self.life
            .dom
            .diet
            .set_creative(crate::actions::LOCAL_PLAYER, false);
        if self.life.dom.rec().is_dead() {
            self.life.hunger.reset_eating();
            return;
        }
        #[cfg(feature = "factory")]
        self.tick_nourish(s, ms);
        if self.life.dom.limits().sprint_blocked {
            input.movement.sprint = false;
            input.sprint_pressed = false;
        }
        let food = s
            .inv
            .held()
            .and_then(|h| s.items.get(h.item).food.as_ref().map(|_| h.item));
        let hungry = preset
            .bar_max
            .is_some_and(|m| self.life.dom.player_diet().bar() < m);
        let (Some(item), true, true) = (food, hungry, input.use_held) else {
            self.life.hunger.reset_eating();
            return;
        };
        let host = &mut self.life.hunger;
        if host.eating_item != Some(item) {
            host.reset_eating();
            host.eating_item = Some(item);
        }
        // 吃的时候右键不再触发放置或打开方块。
        input.use_pressed = false;
        input.use_held = false;
        host.eating_ms = host.eating_ms.saturating_add(ms);
        if host.eating_ms >= EAT_MS {
            self.life_eat(s);
            self.life.hunger.reset_eating();
        }
    }

    /// 滋养护符：饿过半时替玩家吃背包里第一样吃得下的东西。联机的进食由服务端结算，
    /// 本机拿不到饱腹值，这里只管单机。
    #[cfg(feature = "factory")]
    fn tick_nourish(&mut self, s: &mut Survival<'_>, ms: u32) {
        let (Some(max), bar) = (self.preset().bar_max, self.life.dom.player_diet().bar()) else {
            return;
        };
        let Some(charm) = self.life.nourish.as_mut() else {
            return;
        };
        if self.remote_life.is_some() || !charm.due(u64::from(ms), u32::from(bar), u32::from(max)) {
            return;
        }
        let food: Vec<usize> = (0..s.inv.inv.len())
            .filter(|&i| {
                let item = s.inv.inv.get(i).map(|h| h.item);
                item.is_some_and(|id| s.items.get(id).food.is_some())
            })
            .collect();
        for slot in food {
            if self.life_eat_slot(s, slot) {
                break;
            }
        }
    }

    /// 饱腹条快照。
    pub fn hunger_view(&self) -> HungerView {
        let h = &self.life.hunger;
        HungerView {
            bar: self.life.dom.player_diet().bar(),
            max: self.preset().bar_max.unwrap_or(0),
            saturation: self.life.dom.player_diet().saturation(),
            shaking: self.life.dom.player_diet().shaking(),
            eating: (h.eating_ms as f32 / EAT_MS as f32).min(1.0),
            intensity: self.life.dom.player_diet().level(),
        }
    }

    pub fn diet(&self) -> Intensity {
        self.life.dom.player_diet().level()
    }

    /// 改饮食强度。调高需要 `force`（命令、世界设置里明确允许时）；调低随时可以。
    /// 换强度后饱腹条重新装满。返回是否生效。
    pub fn set_diet(&mut self, to: Intensity, force: bool) -> bool {
        if !self.life.dom.change_level(to, force) {
            return false;
        }
        self.life.hunger.reset_eating();
        true
    }

    /// 四类营养和十二餐多样性，供界面读取。
    pub fn nutrition(&self) -> Nutrition {
        self.life.dom.player_diet().nutrition(&DietRules {
            nutrients: true,
            variety: true,
        })
    }

    /// 原有两列文本可读，额外记录营养、进食历史及不足衰减周期的余量。
    pub fn hunger_text(&self) -> String {
        self.life.dom.player_diet().text()
    }
    /// 损坏的饮食存档不得部分覆盖本局数据。
    pub fn restore_hunger(&mut self, text: &str) {
        if self.life.dom.restore_diet(text) {
            self.life.hunger.reset_eating();
        }
    }
}
