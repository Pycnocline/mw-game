//! 饮食与厨房运行时系统：时间衰减、营养多样化加成与厨房事件。

use crate::{codec, commands, DIET_ID};
use mw_diet::{combine, DietRules, Intensity, Kitchen};
use mw_runtime::{Context, Stage, System, Wake};
use std::collections::BTreeMap;

pub(crate) use crate::model::Member;
pub use crate::model::{DietSnapshot, DishCooked, MealEaten, PlayerDietView};

/// 管理玩家饥饿衰减、营养均衡、菜品多样性与厨房供料的运行时系统。
#[derive(Clone)]
pub struct DietSystem {
    pub(crate) now_ms: u64,
    pub(crate) intensity: Intensity,
    pub(crate) rules: DietRules,
    pub(crate) players: BTreeMap<u32, Member>,
    pub(crate) kitchen: Kitchen,
    pub(crate) total_meals_eaten: u64,
    pub(crate) total_cooked: u64,
    pub(crate) dirty: bool,
    pub(crate) queued_meals: Vec<MealEaten>,
    pub(crate) queued_cooked: Vec<DishCooked>,
}

impl Default for DietSystem {
    fn default() -> Self {
        Self::empty()
    }
}

impl DietSystem {
    /// 构造默认标准饥饿模式、启用营养与多样性规则的空饮食系统。
    pub fn empty() -> Self {
        Self {
            now_ms: 0,
            intensity: Intensity::Standard,
            rules: DietRules {
                nutrients: true,
                variety: true,
            },
            players: BTreeMap::new(),
            kitchen: Kitchen::default(),
            total_meals_eaten: 0,
            total_cooked: 0,
            dirty: false,
            queued_meals: Vec::new(),
            queued_cooked: Vec::new(),
        }
    }

    fn wake(&self) -> Wake {
        if self.dirty || !self.queued_meals.is_empty() || !self.queued_cooked.is_empty() {
            return Wake::EveryTick;
        }
        self.players
            .values()
            .filter_map(|m| m.diet.next_decay())
            .min()
            .and_then(|dt| self.now_ms.checked_add(dt))
            .map_or(Wake::Idle, Wake::At)
    }
    fn advance_to(&mut self, now: u64) {
        let dt = now - self.now_ms;
        for p in self.players.values_mut() {
            p.diet.advance(dt);
        }
        self.now_ms = now;
    }
}

impl System for DietSystem {
    type Snapshot = DietSnapshot;

    fn name(&self) -> &'static str {
        DIET_ID
    }

    fn stage(&self) -> Stage {
        Stage::Sim
    }

    fn first_wake(&self) -> Wake {
        self.wake()
    }
    fn wake_after_command(&self, _: u64) -> Option<Wake> {
        Some(self.wake())
    }

    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        self.advance_to(ctx.now_ms());
        for ev in self.queued_meals.drain(..) {
            ctx.emit(ev);
        }
        for ev in self.queued_cooked.drain(..) {
            ctx.emit(ev);
        }
        self.dirty = false;
        ctx.changed();
        self.wake()
    }

    fn command(&mut self, now_ms: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        if now_ms < self.now_ms {
            return Err("饮食时钟倒退".into());
        }
        let mut next = self.clone();
        next.advance_to(now_ms);
        let result = commands::exec_cmd(&mut next, now_ms, payload)?;
        *self = next;
        Ok(result)
    }
    fn command_as(&mut self, who: u64, now: u64, bytes: &[u8]) -> Result<Vec<u8>, String> {
        let text = std::str::from_utf8(bytes).map_err(|_| "命令应为文本")?;
        let mut args = text.split_ascii_whitespace();
        if who != 0
            && matches!(
                args.next(),
                Some("player_join" | "eat" | "cook" | "prepare" | "consume" | "bag_put")
            )
            && args.next().and_then(|s| s.parse::<u64>().ok()) != Some(who)
        {
            return Err("无权操作其他玩家的饮食".into());
        }
        self.command(now, bytes)
    }

    fn snapshot(&self) -> DietSnapshot {
        let preset = self.intensity.preset();
        let players: Vec<PlayerDietView> = self
            .players
            .iter()
            .map(|(&player, p)| PlayerDietView {
                player,
                bag: p.bag.clone(),
                hunger_bar: p.diet.hunger.bar,
                status: p.diet.hunger.status(&preset),
                zero_effect: p.diet.hunger.zero_effect(&preset),
                nutrients: p.diet.nutrients.vals,
                variety_distinct: p.diet.variety.distinct(),
                variety_tier: p.diet.variety.tier(),
                buffs: combine(&self.rules, &p.diet.nutrients, &p.diet.variety),
            })
            .collect();
        DietSnapshot {
            now_ms: self.now_ms,
            intensity: self.intensity,
            rules: self.rules,
            player_count: players.len(),
            kitchen_water_micro: self.kitchen.water_micro,
            kitchen_cabinets: self.kitchen.cabinets.len(),
            total_meals_eaten: self.total_meals_eaten,
            total_cooked: self.total_cooked,
            players,
        }
    }

    fn save(&self) -> Vec<u8> {
        codec::save_state(self)
    }

    fn restore(&self, version: u32, bytes: &[u8]) -> Result<Self, String> {
        codec::restore_state(self.version(), version, bytes)
    }
}
