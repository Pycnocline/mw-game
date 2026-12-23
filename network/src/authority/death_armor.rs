//! 服务端护甲减伤与耐久损耗：与单机共用 `mw-items::ArmorStats` 与 `mw-mod-player::Op::DamageArmor`。

use super::state::AuthorityState;
use anyhow::{anyhow, Result};
use mw_mod_player::{Mode, Op, Plan, PlayerDomain, PlayerStage};
use mw_mod_vitals::DamageSource;
use mw_runtime::action::Domain;
use mw_session::PlayerId;

/// 按当前穿戴护甲计算减伤后的伤害值与待扣耐久的原始伤害。
///
/// 仅在生存模式且伤害来源不穿透护甲时生效；无护甲值时不记录磨损。
pub(super) fn mitigate_damage(
    state: &AuthorityState,
    player: PlayerId,
    amount: u32,
    cause: DamageSource,
) -> (u32, Option<u32>) {
    let Some(core) = state.players.state.core(player.0) else {
        return (amount, None);
    };
    if core.mode != Mode::Survival || cause.bypasses_armor() {
        return (amount, None);
    }
    let armor = core.active().armor_stats(state.players.registry());
    let reduced = armor.reduce_damage(amount);
    (reduced, (armor.defense > 0).then_some(amount))
}

/// 将一次已生效命中对应的护甲磨损合并到当前步骤的玩家差量中。
///
/// 与遗物/散落写入共用同一份 `PlayerStage` 时互不冲突：遗物搬运主背包，磨损仅改护甲槽。
pub(super) fn apply_armor_wear(
    state: &AuthorityState,
    player: PlayerId,
    raw_damage: u32,
    stage: &mut PlayerStage,
) -> Result<()> {
    let plan = Plan {
        player: player.0,
        op: Op::DamageArmor { raw_damage },
    };
    PlayerDomain::apply(&state.players.state, stage, &plan)
        .map_err(|r| anyhow!("armor wear rejected: {r:?}"))
}
