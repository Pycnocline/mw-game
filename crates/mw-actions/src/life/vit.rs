//! 受伤与推进：体征、饮食的统一入口，宿主不必分别调两个域。

use super::{LifePlans, LifeViews};
use crate::Part;
use mw_mod_diet::{DietDomain, Intent as DietIntent, Op as DietOp};
use mw_mod_vitals::{DamageSource, Intent, Op, Surroundings, VitalsDomain};
use mw_runtime::action::{Domain, Reject};

fn vitals(v: &LifeViews<'_>, player: u64, op: Op, plans: &mut LifePlans) -> Result<Part, Reject> {
    let intent = Intent {
        player,
        expect_rev: None,
        op,
    };
    let checked = VitalsDomain::check(v.vitals, &intent)?;
    plans.vitals.push(checked.plan.clone());
    Ok(Part::of::<VitalsDomain>(&checked))
}

pub(crate) fn check_damage(
    v: &LifeViews<'_>,
    player: u64,
    amount: u32,
    cause: DamageSource,
    plans: &mut LifePlans,
) -> Result<Part, Reject> {
    vitals(v, player, Op::Damage { amount, cause }, plans)
}

/// 自然回复是否允许以饮食限制为准，覆盖宿主传入的 `regen`。
pub(crate) fn check_tick(
    v: &LifeViews<'_>,
    player: u64,
    dt_ms: u32,
    mut env: Surroundings,
    plans: &mut LifePlans,
) -> Result<Part, Reject> {
    if let Some(limits) = v.diet.limits(player) {
        env.regen = limits.regen_allowed;
    }
    vitals(v, player, Op::Tick { dt_ms, env }, plans)
}

pub(crate) fn check_elapse(
    v: &LifeViews<'_>,
    player: u64,
    dt_ms: u32,
    sprinting: bool,
    plans: &mut LifePlans,
) -> Result<Part, Reject> {
    let intent = DietIntent {
        player,
        expect_rev: None,
        op: DietOp::Elapse {
            dt_ms: u64::from(dt_ms),
            sprinting,
        },
    };
    let checked = DietDomain::check(v.diet, &intent)?;
    plans.diet.push(checked.plan.clone());
    Ok(Part::of::<DietDomain>(&checked))
}
