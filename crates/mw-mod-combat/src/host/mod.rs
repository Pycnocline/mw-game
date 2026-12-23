//! 战斗玩法包的宿主无关部分：常量与物品声明、地面抽象、刷怪与追击规则、存档壳和攻击结算。
//! 单机（`mw-play`）与实时服务端（`mw-network`）都只经 [`CombatHost`] 驱动 [`crate::CombatSystem`]，
//! 两边只负责把结果写回各自的世界：生物位姿、掉落与玩家伤害。刷怪判定、骰序、追击与伤害公式只有这一份。

mod ai;
mod blinker;
mod burst;
mod data;
mod despawn;
mod driver;
mod ground;
mod hound;
mod idle;
mod knockback;
mod save;
mod sites;
mod spawn;
mod steps;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_blinker;
#[cfg(test)]
mod tests_burst;
#[cfg(test)]
mod tests_cave;
#[cfg(test)]
mod tests_despawn;
#[cfg(test)]
mod tests_hound;
#[cfg(test)]
mod tests_idle;
#[cfg(test)]
mod tests_kinds;
#[cfg(test)]
mod tests_knockback;
#[cfg(test)]
mod tests_sites;

pub use ai::{AiOutput, MobHit, Target};
pub use burst::Burst;
pub use data::*;
pub use despawn::{
    count_mobs_within_cap, dist_sq_mm, nearest_player_dist_sq, should_despawn_roll, MobCandidate,
    DESPAWN_ROLL_TAG,
};
pub use driver::{ActorInfo, ActorLookup, CombatHost, Strike};
pub use ground::{
    line_clear, open_above, sky_penalty, standable_feet, Cell, Ground, NIGHT_SKY_PENALTY,
};
pub use hound::{Feed, HoundBark, HoundOutput};
pub use mw_combat::tools_hostile_fauna_later::{Bark, Compass, HOUND_MIN_STAGE};
pub use mw_combat::{
    blast_impulse, melee_impulse, KnockbackProfile, DEFAULT_WEAPON_KNOCKBACK, KNOCKBACK_STEP_MS,
    KNOCKBACK_STUN_MS, MELEE_INVULN_MS, PLAYER_ATTACK_COOLDOWN_MS,
};
pub use save::{is_current_layout, validate, version_of};
pub use sites::{site_of, Settled, SiteKind, MAX_CATCH_UP_STEPS};
pub use spawn::{roll_elite, Calm, SpawnPlan};
pub use steps::mob_steps;
