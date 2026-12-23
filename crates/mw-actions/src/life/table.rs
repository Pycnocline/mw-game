//! 生命与世界类操作表：检查顺序、应用顺序与守恒白名单。

use super::LifeKind;
pub use crate::table::{CONTAINERS, PLAYER, TERRAIN};
use mw_runtime::action::Reason;

/// 体征域名。
pub const VITALS: &str = mw_mod_vitals::VITALS_ID;
/// 饮食域名。
pub const DIET: &str = mw_mod_diet::DIET_ID;
/// 环境域名。
pub const ENVIRONMENT: &str = mw_mod_environment::ENVIRONMENT_ID;

/// 一种操作的固定流程，含义同 [`crate::OpSpec`]。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LifeSpec {
    /// 操作种类。
    pub kind: LifeKind,
    /// 检查顺序，每个域至多出现一次。
    pub check: &'static [&'static str],
    /// 应用顺序。
    pub apply: &'static [&'static str],
    /// 允许出现的非守恒原因。
    pub allowed: &'static [Reason],
}

static DOOR: LifeSpec = LifeSpec {
    kind: LifeKind::Door,
    check: &[TERRAIN],
    apply: &[TERRAIN],
    allowed: &[],
};
static SLEEP: LifeSpec = LifeSpec {
    kind: LifeKind::Sleep,
    check: &[PLAYER, TERRAIN, ENVIRONMENT],
    apply: &[PLAYER, ENVIRONMENT],
    allowed: &[],
};
static DIE: LifeSpec = LifeSpec {
    kind: LifeKind::Die,
    check: &[VITALS, PLAYER, TERRAIN, CONTAINERS],
    apply: &[TERRAIN, CONTAINERS, PLAYER, VITALS],
    allowed: &[],
};
static EAT: LifeSpec = LifeSpec {
    kind: LifeKind::Eat,
    check: &[DIET, PLAYER],
    apply: &[PLAYER, DIET],
    allowed: &[Reason::Consume],
};
static DAMAGE: LifeSpec = LifeSpec {
    kind: LifeKind::Damage,
    check: &[VITALS, DIET],
    apply: &[VITALS, DIET],
    allowed: &[],
};
static TICK: LifeSpec = LifeSpec {
    kind: LifeKind::Tick,
    check: &[VITALS, DIET],
    apply: &[VITALS, DIET],
    allowed: &[],
};

/// 查某种操作的固定流程。
pub fn spec(kind: LifeKind) -> &'static LifeSpec {
    match kind {
        LifeKind::Door => &DOOR,
        LifeKind::Sleep => &SLEEP,
        LifeKind::Die => &DIE,
        LifeKind::Eat => &EAT,
        LifeKind::Damage => &DAMAGE,
        LifeKind::Tick => &TICK,
    }
}
