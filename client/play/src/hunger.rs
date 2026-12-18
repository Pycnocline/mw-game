//! 饥饿与进食：把 `mw-diet` 的饱腹条接到玩家上。
//!
//! 规则（强度预设、下降节奏、饱腹为 0 的影响）都在 `mw-diet`；这里负责“玩家做了什么”：
//! 右键长按手里的食物吃掉一件、饱腹条随游戏时间下降、饱腹为 0 时停止自然回复（严格强度
//! 还不能疾跑）。创造模式不消耗。任何强度下都不扣生命值。

use crate::game::VoxelGame;
use crate::survival::{Mode, Survival};
use mw_diet::{effective_satiety, Hunger, Intensity, Preset, ZeroEffect};
use mw_items::ItemId;
use mw_player::FrameInput;

/// 吃一件食物要按住右键的毫秒数。
pub const EAT_MS: u32 = 1600;

/// 给界面画饱腹条用的快照。轻松强度没有饱腹条，`max` 为 0。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HungerView {
    pub bar: u8,
    pub max: u8,
    /// 正在吃时的进度，0..=1。
    pub eating: f32,
    pub intensity: Intensity,
}

pub(crate) struct HungerHost {
    pub intensity: Intensity,
    pub hunger: Hunger,
    eating_ms: u32,
    eating_item: Option<ItemId>,
    carry_ms: f32,
}

impl HungerHost {
    pub fn new() -> Self {
        let intensity = Intensity::Relaxed;
        Self {
            intensity,
            hunger: Hunger::new(&intensity.preset()),
            eating_ms: 0,
            eating_item: None,
            carry_ms: 0.0,
        }
    }

    pub fn preset(&self) -> Preset {
        self.intensity.preset()
    }

    /// 自然回复是否允许：饱腹为 0 时停止。
    pub fn regen_ok(&self) -> bool {
        self.hunger.zero_effect(&self.preset()) == ZeroEffect::None
    }

    fn reset_eating(&mut self) {
        self.eating_ms = 0;
        self.eating_item = None;
    }
}

impl VoxelGame {
    /// 每帧一次，在玩家移动之前：推进饱腹、处理进食、按饱腹限制疾跑。
    pub(crate) fn tick_hunger(
        &mut self,
        input: &mut FrameInput,
        survival: Option<&mut Survival<'_>>,
        dt: f32,
    ) {
        let preset = self.life.hunger.preset();
        let host = &mut self.life.hunger;
        let Some(s) = survival.filter(|s| s.mode == Mode::Survival) else {
            host.reset_eating();
            host.hunger = Hunger::new(&preset);
            return;
        };
        if self.life.vitals.is_dead() {
            host.reset_eating();
            return;
        }
        host.carry_ms += dt * 1000.0;
        let ms = host.carry_ms as u32;
        host.carry_ms -= ms as f32;
        host.hunger.tick(&preset, u64::from(ms));
        if host.hunger.zero_effect(&preset) == ZeroEffect::NoRegenNoSprint {
            input.movement.sprint = false;
            input.sprint_pressed = false;
        }
        let food = s
            .inv
            .held()
            .and_then(|h| s.items.get(h.item).food.clone().map(|f| (h.item, f)));
        let hungry = preset.bar_max.is_some_and(|m| host.hunger.bar < m);
        let (Some((item, food)), true, true) = (food, hungry, input.use_held) else {
            host.reset_eating();
            return;
        };
        if host.eating_item != Some(item) {
            host.reset_eating();
            host.eating_item = Some(item);
        }
        // 吃的时候右键不再触发放置或打开方块。
        input.use_pressed = false;
        input.use_held = false;
        host.eating_ms += ms;
        if host.eating_ms >= EAT_MS {
            s.inv.inv.take_from(s.inv.selected, 1);
            host.hunger
                .eat(&preset, effective_satiety(food.satiety, &preset));
            host.reset_eating();
        }
    }

    /// 饱腹条快照。
    pub fn hunger_view(&self) -> HungerView {
        let h = &self.life.hunger;
        HungerView {
            bar: h.hunger.bar,
            max: h.preset().bar_max.unwrap_or(0),
            eating: (h.eating_ms as f32 / EAT_MS as f32).min(1.0),
            intensity: h.intensity,
        }
    }

    pub fn diet(&self) -> Intensity {
        self.life.hunger.intensity
    }

    /// 改饮食强度。调高需要 `force`（命令、世界设置里明确允许时）；调低随时可以。
    /// 换强度后饱腹条重新装满。返回是否生效。
    pub fn set_diet(&mut self, to: Intensity, force: bool) -> bool {
        let h = &mut self.life.hunger;
        if h.intensity == to || (!force && !h.intensity.can_change_to(to)) {
            return false;
        }
        h.intensity = to;
        h.hunger = Hunger::new(&to.preset());
        h.reset_eating();
        true
    }

    /// 强度与饱腹存成文本：`strict 12`。
    pub fn hunger_text(&self) -> String {
        let h = &self.life.hunger;
        format!("{} {}", level_key(h.intensity), h.hunger.bar)
    }

    pub fn restore_hunger(&mut self, text: &str) {
        let mut it = text.split_whitespace();
        let Some(level) = it.next().and_then(level_of) else {
            return;
        };
        self.set_diet(level, true);
        if let (Some(bar), Some(max)) = (
            it.next().and_then(|b| b.parse::<u8>().ok()),
            self.life.hunger.preset().bar_max,
        ) {
            self.life.hunger.hunger.bar = bar.min(max);
        }
    }
}

/// 强度的命令与存档用名。
pub fn level_key(i: Intensity) -> &'static str {
    match i {
        Intensity::Relaxed => "relaxed",
        Intensity::Standard => "standard",
        Intensity::Strict => "strict",
    }
}

pub fn level_of(key: &str) -> Option<Intensity> {
    [Intensity::Relaxed, Intensity::Standard, Intensity::Strict]
        .into_iter()
        .find(|i| level_key(*i) == key)
}
