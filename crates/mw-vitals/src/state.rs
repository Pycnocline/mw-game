//! 生命状态与每帧推进。

use crate::types::{fall_damage, Hit, Surroundings};
use crate::{DamageSource, VitalsConfig};

#[derive(Clone, Debug)]
pub struct Vitals {
    pub cfg: VitalsConfig,
    pub(crate) health: u32,
    pub(crate) air_ms: u32,
    pub(crate) burning_ms: u32,
    pub(crate) invuln_ms: u32,
    pub(crate) since_hurt_ms: u32,
    pub(crate) regen_ms: u32,
    pub(crate) lava_ms: u32,
    pub(crate) burn_ms: u32,
    pub(crate) drown_ms: u32,
    pub(crate) suffocate_ms: u32,
    pub(crate) void_ms: u32,
    pub(crate) starve_ms: u32,
    pub(crate) dead: bool,
    pub(crate) invulnerable: bool,
}

impl Default for Vitals {
    fn default() -> Self {
        Self::new(VitalsConfig::default())
    }
}

impl Vitals {
    pub fn new(cfg: VitalsConfig) -> Self {
        Self {
            health: cfg.max_health,
            air_ms: cfg.max_air_ms,
            burning_ms: 0,
            invuln_ms: 0,
            since_hurt_ms: cfg.regen_delay_ms,
            regen_ms: 0,
            // 第一次接触时立刻受伤：计时器从“已满一个间隔”起步。
            lava_ms: cfg.lava_interval_ms,
            burn_ms: 0,
            drown_ms: 0,
            suffocate_ms: cfg.suffocate_interval_ms,
            void_ms: cfg.void_interval_ms,
            starve_ms: 0,
            dead: false,
            invulnerable: false,
            cfg,
        }
    }

    pub fn config(&self) -> &VitalsConfig {
        &self.cfg
    }

    pub fn health(&self) -> u32 {
        self.health
    }

    pub fn max_health(&self) -> u32 {
        self.cfg.max_health
    }

    /// 剩余氧气，毫秒。
    pub fn air_ms(&self) -> u32 {
        self.air_ms
    }

    pub fn burning(&self) -> bool {
        self.burning_ms > 0
    }

    pub fn is_dead(&self) -> bool {
        self.dead
    }

    pub fn invulnerable(&self) -> bool {
        self.invulnerable
    }

    /// 创造模式免伤：除 [`DamageSource::Command`] 外一律无效。
    pub fn set_invulnerable(&mut self, on: bool) {
        self.invulnerable = on;
        if on {
            self.burning_ms = 0;
        }
    }

    /// 受到伤害。`amount` 是护甲和盾牌处理之后实际受到的点数。没有生效（免伤、无敌时间、
    /// 已死亡、点数为 0）返回 `None`。
    pub fn apply_damage(&mut self, source: DamageSource, amount: u32) -> Option<Hit> {
        if self.dead || amount == 0 {
            return None;
        }
        if !source.bypasses_protection() && (self.invulnerable || self.invuln_ms > 0) {
            return None;
        }
        let floor = if source == DamageSource::Starvation {
            self.cfg.starve_floor
        } else {
            u32::from(source.is_environmental() && !self.cfg.env_can_kill)
        };
        let left = self
            .health
            .saturating_sub(amount)
            .max(floor.min(self.health));
        let taken = self.health - left;
        if taken == 0 {
            return None;
        }
        self.health = left;
        self.invuln_ms = self.cfg.invuln_ms;
        self.since_hurt_ms = 0;
        self.regen_ms = 0;
        self.dead = left == 0;
        Some(Hit {
            source,
            amount: taken,
            died: self.dead,
        })
    }

    /// 落地：`fall` 是这次下落的高度，方块。
    pub fn land(&mut self, fall: f32) -> Option<Hit> {
        self.apply_damage(DamageSource::Fall, fall_damage(&self.cfg, fall))
    }

    /// 回复生命，返回实际回复的点数。死亡后无效。
    pub fn heal(&mut self, n: u32) -> u32 {
        if self.dead {
            return 0;
        }
        let to = self.health.saturating_add(n).min(self.cfg.max_health);
        let got = to - self.health;
        self.health = to;
        got
    }

    /// 重生：满生命、满氧气，不再着火。
    pub fn respawn(&mut self) {
        let invulnerable = self.invulnerable;
        *self = Self::new(self.cfg.clone());
        self.invulnerable = invulnerable;
        self.invuln_ms = self.cfg.respawn_invuln_ms;
    }

    // 同一轮内没有时间流逝。进入无敌期、死亡或触及保护下限后，余下同源伤害也无效。
    fn repeat_hit(&mut self, hits: &mut Vec<Hit>, source: DamageSource, amount: u32, n: u64) {
        for _ in 0..n {
            let Some(hit) = self.apply_damage(source, amount) else {
                break;
            };
            hits.push(hit);
        }
    }

    /// 推进 `dt_ms` 毫秒，返回这段时间里生效的伤害（先发生的在前）。
    pub fn tick(&mut self, env: &Surroundings, dt_ms: u32) -> Vec<Hit> {
        self.tick_with_heal(env, dt_ms).0
    }

    /// 推进 `dt_ms` 毫秒，返回 `(生效的伤害, 本段自然回复生命点数)`。
    pub fn tick_with_heal(&mut self, env: &Surroundings, dt_ms: u32) -> (Vec<Hit>, u32) {
        let mut hits = Vec::new();
        if self.dead {
            return (hits, 0);
        }
        let cfg = self.cfg.clone();
        self.invuln_ms = self.invuln_ms.saturating_sub(dt_ms);
        self.since_hurt_ms = self.since_hurt_ms.saturating_add(dt_ms);

        // 熔岩：每个间隔一次，接触的第一刻立即生效，并点燃。
        if env.in_lava {
            self.burning_ms = cfg.burn_ms;
        } else {
            self.burning_ms = self.burning_ms.saturating_sub(dt_ms);
        }
        if env.in_water || self.invulnerable {
            self.burning_ms = 0;
        }
        let n = due(
            &mut self.lava_ms,
            env.in_lava,
            dt_ms,
            cfg.lava_interval_ms,
            true,
        );
        self.repeat_hit(&mut hits, DamageSource::Lava, cfg.lava_damage, n);
        // 着火：熔岩在烧时不重复算。
        let burning = self.burning() && !env.in_lava;
        let n = due(
            &mut self.burn_ms,
            burning,
            dt_ms,
            cfg.burn_interval_ms,
            false,
        );
        self.repeat_hit(&mut hits, DamageSource::Fire, cfg.burn_damage, n);
        // 氧气：头在水里才消耗，耗尽后每个间隔受一次伤；出水后快速恢复。
        let max_air = env.effective_max_air(&cfg);
        if env.head_in_water {
            self.air_ms = self.air_ms.min(max_air).saturating_sub(dt_ms);
        } else {
            self.air_ms = self
                .air_ms
                .saturating_add(dt_ms.saturating_mul(cfg.air_refill))
                .min(max_air);
        }
        let drowning = env.head_in_water && self.air_ms == 0;
        let n = due(
            &mut self.drown_ms,
            drowning,
            dt_ms,
            cfg.drown_interval_ms,
            false,
        );
        self.repeat_hit(&mut hits, DamageSource::Drowning, cfg.drown_damage, n);
        let n = due(
            &mut self.suffocate_ms,
            env.head_in_solid,
            dt_ms,
            cfg.suffocate_interval_ms,
            true,
        );
        self.repeat_hit(
            &mut hits,
            DamageSource::Suffocation,
            cfg.suffocate_damage,
            n,
        );
        let n = due(
            &mut self.void_ms,
            env.below_void,
            dt_ms,
            cfg.void_interval_ms,
            true,
        );
        self.repeat_hit(&mut hits, DamageSource::Void, cfg.void_damage, n);
        // 饥饿：饱食归零时按间隔扣血，受 starve_floor 保护。
        let starving = env.starving && !self.invulnerable;
        let n = due(
            &mut self.starve_ms,
            starving,
            dt_ms,
            cfg.starve_interval_ms,
            false,
        );
        self.repeat_hit(&mut hits, DamageSource::Starvation, cfg.starve_damage, n);
        // 自然回复：受伤后过一阵才开始；满饱食且有饱和度走快速间隔。
        let mut healed = 0;
        let eligible = env.regen && !self.dead && self.health < cfg.max_health;
        if eligible && self.since_hurt_ms >= cfg.regen_delay_ms {
            let interval = if env.fast_regen {
                cfg.fast_regen_interval_ms
            } else {
                cfg.regen_interval_ms
            };
            let points = due(&mut self.regen_ms, true, dt_ms, interval, false);
            healed = self.heal(points.min(u64::from(cfg.max_health)) as u32);
        } else {
            self.regen_ms = 0;
        }
        (hits, healed)
    }

    /// 存档文本：`生命 氧气毫秒`。
    pub fn to_text(&self) -> String {
        format!("{} {}", self.health, self.air_ms)
    }

    /// 读回 [`Self::to_text`]。读不懂或生命为 0（死在存档里）时给满生命，
    /// 免得读档就是一具尸体。
    pub fn restore(&mut self, text: &str) {
        let mut it = text
            .split_whitespace()
            .filter_map(|t| t.parse::<u32>().ok());
        if let (Some(h), Some(a)) = (it.next(), it.next()) {
            if h > 0 {
                self.health = h.min(self.cfg.max_health);
                self.air_ms = a.min(self.cfg.max_air_ms.saturating_mul(10));
            }
        }
    }
}

/// 计时器：`active` 时累加 `dt`，返回这次跨过了几个间隔。不活跃时复位：
/// `immediate` 为真则复位到“已满一个间隔”，下次一接触就生效；否则复位到 0。
fn due(timer: &mut u32, active: bool, dt: u32, interval: u32, immediate: bool) -> u64 {
    if !active {
        *timer = if immediate { interval } else { 0 };
        return 0;
    }
    // 首次触发还包含预置的一个间隔。即使 dt 能用 u32 表示，两者之和也可能超过上限。
    let interval = u64::from(interval.max(1));
    let elapsed = u64::from(*timer) + u64::from(dt);
    *timer = (elapsed % interval) as u32;
    elapsed / interval
}
