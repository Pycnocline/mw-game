//! 受伤、回复、体征与饮食推进、重生：只动体征与饮食两个域。

use crate::game::VoxelGame;
use mw_actions::life::LifeAction;
use mw_items::ItemRegistry;
use mw_mod_diet::Op as DietOp;
use mw_mod_vitals::{Op as VitalsOp, MAX_TICK_MS};
use mw_vitals::{DamageSource, Hit, Surroundings};
use std::sync::Arc;

impl VoxelGame {
    pub(crate) fn life_items(&self) -> Arc<ItemRegistry> {
        self.dim.simulation.state().base.items.clone()
    }

    /// 受伤：经 `run_life` 的 `Damage`。返回实际生效的一击，被免伤、无敌时间或点数为 0 吞掉时为 `None`。
    pub(crate) fn life_damage(&mut self, source: DamageSource, amount: u32) -> Option<Hit> {
        let now = self.dim.simulation.now_ms();
        // 护盾挡直接命中；命令与掉出世界不挡。
        #[cfg(feature = "factory")]
        let amount = match &mut self.life.shield {
            Some(shield) if !matches!(source, DamageSource::Command | DamageSource::Void) => {
                shield.absorb(now, amount)
            }
            _ => amount,
        };
        if amount == 0 {
            return None;
        }
        let raw_amount = amount;
        let amount = if source.bypasses_armor() {
            raw_amount
        } else {
            self.life.armor.reduce_damage(raw_amount)
        };
        let op = VitalsOp::Damage {
            amount,
            cause: source,
        };
        let hit = self.life.dom.preview(op).hits.first().copied();
        let action = LifeAction::Damage {
            amount,
            cause: source,
        };
        let items = self.life_items();
        self.life.dom.light(&items, action, now).ok()?;
        if hit.is_some() && !source.bypasses_armor() && self.life.armor.defense > 0 {
            self.life.pending_armor_wear.push(raw_amount);
        }
        hit
    }

    /// 结算本帧排队中的护甲耐久损耗并刷新护甲属性快照。
    pub(crate) fn drain_armor_wear(
        &mut self,
        survival: Option<&mut crate::survival::Survival<'_>>,
    ) {
        let pending = std::mem::take(&mut self.life.pending_armor_wear);
        if let Some(s) = survival {
            if s.mode == crate::survival::Mode::Survival && !pending.is_empty() {
                for raw in pending {
                    s.inv.damage_worn_armor(s.items, raw);
                }
            }
            self.life.armor = s.inv.armor_stats(s.items);
        }
    }

    /// 推进体征与饮食 `ms` 游戏毫秒，周围情况在这段时间内不变。返回这段时间里生效的伤害。
    ///
    /// 体征域把毫秒切成固定 50 ms 的步长并保留余数，所以同样的游戏时间在 30 帧还是 144 帧下
    /// 结果一致。饮食的自然回复限制由 `run_life` 按饮食域覆盖，这里同步算好供预演使用。
    pub(crate) fn life_tick(
        &mut self,
        mut env: Surroundings,
        ms: u32,
        mut activity: mw_mod_diet::Activity,
    ) -> Vec<Hit> {
        let now = self.dim.simulation.now_ms();
        let limits = self.life.dom.limits();
        env.regen = limits.regen_allowed;
        env.fast_regen = limits.fast_regen;
        env.starving = limits.starving;
        let items = self.life_items();
        let mut hits = Vec::new();
        let mut left = ms;
        while left > 0 || !activity.is_empty() {
            let dt_ms = left.min(MAX_TICK_MS);
            left -= dt_ms;
            let chunk_act = std::mem::take(&mut activity);
            let preview = self.life.dom.preview(VitalsOp::Tick { dt_ms, env });
            let action = LifeAction::Tick {
                dt_ms,
                env,
                sprinting: chunk_act.sprint_mm > 0 || chunk_act.sprint_jumps > 0,
                activity: chunk_act,
            };
            if self.life.dom.light(&items, action, now).is_ok() {
                hits.extend(preview.hits);
            }
            if dt_ms == 0 {
                break;
            }
        }
        hits
    }

    /// 回复生命，返回实际回复的点数。
    pub(crate) fn life_heal(&mut self, n: u32) -> u32 {
        if n == 0 {
            return 0;
        }
        let now = self.dim.simulation.now_ms();
        let before = self.life.dom.rec().health();
        let _ = self.life.dom.vitals_op(VitalsOp::Heal { amount: n }, now);
        self.life.dom.rec().health() - before
    }

    /// 重生：体征满格，饱腹条补满，进食进度清零。
    pub(crate) fn life_revive(&mut self) {
        let now = self.dim.simulation.now_ms();
        let _ = self.life.dom.vitals_op(VitalsOp::Respawn, now);
        let _ = self.life.dom.diet_op(DietOp::Refill, now);
        self.life.hunger.reset_eating();
    }
}
