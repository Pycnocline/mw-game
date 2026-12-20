//! 玩家生命值、氧气和伤害规则：整数点数、整数毫秒，不依赖任何包。
//!
//! 宿主（`mw-play`）每帧告诉本包玩家周围的情况（[`Surroundings`]）和过去的毫秒数，
//! 本包返回这段时间里受到的伤害（[`Hit`]）；战斗、熔岩、爆炸等其他系统直接调用
//! [`Vitals::apply_damage`]，传入 [`DamageSource`]。护甲和盾牌由调用方先用 `mw-combat`
//! 的 `resolve` 算好“实际受到”的点数再传进来，本包只管生命。
//!
//! 设计取向（见 docs/design）：任何强度下都不会饿死，所以没有饥饿伤害来源；
//! 饱腹为 0 时只是停止自然回复，由宿主在 `Surroundings::regen` 里表达。
//! `VitalsConfig::env_can_kill` 为假时，环境伤害（摔落、熔岩、火、溺水、窒息、虚空）最多把生命
//! 打到 1 点，不直接致死。

mod config;
mod snapshot;
mod source;
mod state;
mod types;

pub use config::VitalsConfig;
pub use snapshot::Snapshot;
pub use source::DamageSource;
pub use state::Vitals;
pub use types::{fall_damage, Hit, Surroundings};
