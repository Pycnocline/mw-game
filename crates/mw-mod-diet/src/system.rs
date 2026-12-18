//! 饮食与厨房运行时系统：时间衰减、营养多样化加成与厨房事件。

use crate::{codec, commands, DIET_ID};
use mw_diet::{combine, DietRules, Intensity, Kitchen};
use mw_runtime::{Context, Stage, System, Wake};
use std::collections::BTreeMap;

pub(crate) use crate::model::PlayerDiet;
pub use crate::model::{DietSnapshot, DishCooked, MealEaten, PlayerDietView};

/// 管理玩家饥饿衰减、营养均衡、菜品多样性与厨房供料的运行时系统。
pub struct DietSystem {
    pub(crate) now_ms: u64,
    pub(crate) intensity: Intensity,
    pub(crate) rules: DietRules,
    pub(crate) players: BTreeMap<u32, PlayerDiet>,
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
        if !self.players.is_empty()
            || self.dirty
            || !self.queued_meals.is_empty()
            || !self.queued_cooked.is_empty()
        {
            Wake::EveryTick
        } else {
            Wake::Idle
        }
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
        Wake::Idle
    }

    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        let before = self.snapshot();
        let now = ctx.now_ms();
        let dt = now.saturating_sub(self.now_ms);
        if dt > 0 {
            let preset = self.intensity.preset();
            for p in self.players.values_mut() {
                p.hunger.tick(&preset, dt);
                p.nutrients.tick(dt);
            }
            self.now_ms = now;
        }
        for ev in self.queued_meals.drain(..) {
            ctx.emit(ev);
        }
        for ev in self.queued_cooked.drain(..) {
            ctx.emit(ev);
        }
        if self.dirty || self.snapshot() != before {
            self.dirty = false;
            ctx.changed();
        }
        self.wake()
    }

    fn command(&mut self, now_ms: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        commands::exec_cmd(self, now_ms, payload)
    }

    fn snapshot(&self) -> DietSnapshot {
        let preset = self.intensity.preset();
        let players: Vec<PlayerDietView> = self
            .players
            .iter()
            .map(|(&player, p)| PlayerDietView {
                player,
                hunger_bar: p.hunger.bar,
                status: p.hunger.status(&preset),
                zero_effect: p.hunger.zero_effect(&preset),
                nutrients: p.nutrients.vals,
                variety_distinct: p.variety.distinct(),
                variety_tier: p.variety.tier(),
                buffs: combine(&self.rules, &p.nutrients, &p.variety),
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
