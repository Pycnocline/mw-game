//! Boiler heat state, warmup/cooldown limits, and manual/signal valve helpers.
//!
//! All heat arithmetic uses exact integer half-milliseconds so every tick
//! frequency and save/reload point yields identical industrial state.

use crate::machine::{Block, Machine};
use crate::world_input::WorldInput;

/// 升温期间每毫秒增加的半毫秒热度（冷到满耗时等于 `warmup_ms`；暂定待平衡）。
pub(crate) const HEAT_UP_HALF_PER_MS: u64 = 2;
/// 停烧期间每毫秒减少的半毫秒热度（满到冷耗时等于 `2 * warmup_ms`，与 `mw-thermal` 一致；暂定待平衡）。
pub(crate) const COOL_DOWN_HALF_PER_MS: u64 = 1;

impl Machine {
    /// Require a world condition before this machine can run.
    pub fn with_world_input(mut self, input: Option<WorldInput>) -> Self {
        self.world_input = input;
        self
    }

    /// Mark this machine as manually/signal controlled (defaults to closed).
    pub fn with_controlled(mut self, controlled: bool) -> Self {
        self.controlled = controlled;
        self
    }

    /// The world condition required by this machine, if any.
    pub fn world_input(&self) -> Option<WorldInput> {
        self.world_input
    }

    /// Whether the machine is currently blocked by its world condition.
    pub fn is_world_blocked(&self) -> bool {
        self.world_blocked
    }

    /// Whether this machine is a manually/signal controlled valve.
    pub fn is_controlled(&self) -> bool {
        self.controlled
    }

    /// Manual open/close toggle state of a controlled machine.
    pub fn valve_open(&self) -> bool {
        self.valve_open
    }

    /// Effective open state: signal override when set, otherwise the manual toggle.
    pub fn effective_open(&self) -> bool {
        self.signal_open.unwrap_or(self.valve_open)
    }

    /// Set the manual open/close toggle of a controlled machine.
    pub fn set_valve_open(&mut self, open: bool) {
        self.valve_open = open;
    }

    /// Override a controlled machine's open state from a signal (`None` falls back to manual).
    pub fn set_signal_open(&mut self, open: Option<bool>) {
        self.signal_open = open;
    }

    /// Cold-to-full warmup duration in game milliseconds (`0` disables warmup).
    pub fn warmup_ms(&self) -> u64 {
        self.warmup_ms
    }

    /// Whole milliseconds of heat currently accumulated (`0..=warmup_ms`).
    pub fn warm_ms(&self) -> u64 {
        self.warm_half_ms / HEAT_UP_HALF_PER_MS
    }

    /// Heat fraction in thousandths (`0..=1000`; always `1000` without warmup).
    pub fn heat_permille(&self) -> u32 {
        let full = self.full_heat_half_ms();
        if full == 0 {
            return 1000;
        }
        (u128::from(self.warm_half_ms.min(full)) * 1000 / u128::from(full)) as u32
    }

    /// Whether this machine has reached full operating heat.
    pub fn is_warm(&self) -> bool {
        self.warmup_ms == 0 || self.warm_half_ms >= self.full_heat_half_ms()
    }

    pub(crate) fn full_heat_half_ms(&self) -> u64 {
        self.warmup_ms.saturating_mul(HEAT_UP_HALF_PER_MS)
    }

    pub(crate) fn is_blocked(&self) -> bool {
        self.paused
            || self.unserved
            || self.world_blocked
            || (self.controlled && !self.effective_open())
    }

    /// 停着的原因；玩家自己关的优先说。
    pub(crate) fn stopped(&self) -> Block {
        match self.unserved && !self.paused {
            true => Block::Unserved,
            false => Block::Switched,
        }
    }

    /// 旁边缺配套就停着，库存和做到一半的进度都留着。
    pub fn set_unserved(&mut self, unserved: bool) {
        self.unserved = unserved;
    }

    /// 是不是因为缺配套停着。
    pub fn is_unserved(&self) -> bool {
        self.unserved
    }

    pub(crate) fn is_cooling(&self) -> bool {
        self.warmup_ms > 0 && self.warm_half_ms > 0
    }

    pub(crate) fn cool_limit(&self) -> u64 {
        if self.is_cooling() {
            self.warm_half_ms.div_ceil(COOL_DOWN_HALF_PER_MS)
        } else {
            u64::MAX
        }
    }

    pub(crate) fn heat_limit(&self) -> u64 {
        let full = self.full_heat_half_ms();
        if self.warm_half_ms < full {
            (full - self.warm_half_ms).div_ceil(HEAT_UP_HALF_PER_MS)
        } else {
            u64::MAX
        }
    }

    pub(crate) fn cool(&mut self, dt_ms: u64) {
        if self.warmup_ms > 0 {
            self.warm_half_ms = self
                .warm_half_ms
                .saturating_sub(dt_ms.saturating_mul(COOL_DOWN_HALF_PER_MS));
        }
    }

    /// Next completion, heat-full or cooldown event and energy-counter headroom.
    pub(crate) fn event_limits(&self, powered: &[bool]) -> (u64, u64) {
        let mut next = u64::MAX;
        let mut power = 0_u64;
        let mut burning = false;
        let warming = self.warmup_ms > 0 && self.warm_half_ms < self.full_heat_half_ms();
        for (batch, &on) in self.batches.iter().zip(powered) {
            if on {
                burning = true;
                if !warming {
                    next = next.min(batch.mode.duration_ms - batch.progress_ms);
                }
                let Some(total) = power.checked_add(batch.mode.power) else {
                    return (next.min(self.heat_limit()), 0);
                };
                power = total;
            }
        }
        if !burning {
            return (self.cool_limit(), u64::MAX);
        }
        if warming {
            next = self.heat_limit();
        }
        let safe = (u64::MAX - self.energy_used)
            .checked_div(power)
            .unwrap_or(u64::MAX);
        (next, safe)
    }

    pub(crate) fn advance_heat_and_progress(&mut self, dt_ms: u64, powered: &[bool]) {
        if self.warmup_ms > 0 {
            let burning = self.batches.iter().zip(powered).any(|(_, &on)| on);
            if !burning {
                self.cool(dt_ms);
                return;
            }
            let full = self.full_heat_half_ms();
            let need = full.saturating_sub(self.warm_half_ms);
            if need > 0 {
                let heat_dt = need.div_ceil(HEAT_UP_HALF_PER_MS);
                let spent = dt_ms.min(heat_dt);
                self.warm_half_ms = self
                    .warm_half_ms
                    .saturating_add(spent.saturating_mul(HEAT_UP_HALF_PER_MS))
                    .min(full);
                for (batch, &on) in self.batches.general().iter().zip(powered) {
                    if on {
                        self.energy_used += batch.mode.power * spent;
                    }
                }
                let rest = dt_ms - spent;
                if rest == 0 {
                    return;
                }
                for (batch, &on) in self.batches.general().iter_mut().zip(powered) {
                    if on {
                        batch.progress_ms += rest;
                        self.energy_used += batch.mode.power * rest;
                    }
                }
                return;
            }
        }
        for (batch, &on) in self.batches.general().iter_mut().zip(powered) {
            if on {
                batch.progress_ms += dt_ms;
                self.energy_used += batch.mode.power * dt_ms;
            }
        }
    }
}
