//! 受伤与推进：体征、饮食的统一入口，宿主不必分别调两个域。

use super::{LifePlans, LifeViews};
use crate::Part;
use mw_mod_diet::{Activity, DietDomain, Intent as DietIntent, Op as DietOp};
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

fn diet(v: &LifeViews<'_>, player: u64, op: DietOp, plans: &mut LifePlans) -> Result<Part, Reject> {
    let intent = DietIntent {
        player,
        expect_rev: None,
        op,
    };
    let checked = DietDomain::check(v.diet, &intent)?;
    plans.diet.push(checked.plan.clone());
    Ok(Part::of::<DietDomain>(&checked))
}

fn non_starve_hits(plans: &LifePlans) -> u32 {
    plans
        .vitals
        .iter()
        .flat_map(|p| &p.outcome.hits)
        .filter(|h| h.source != DamageSource::Starvation)
        .count() as u32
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

pub(crate) fn check_damage_diet(
    v: &LifeViews<'_>,
    player: u64,
    plans: &mut LifePlans,
) -> Result<Part, Reject> {
    let damage_taken = non_starve_hits(plans);
    diet(
        v,
        player,
        DietOp::Exert(Activity {
            damage_taken,
            ..Activity::default()
        }),
        plans,
    )
}

/// 自然回复、快速回血与饥饿扣血均以饮食限制为准，覆盖宿主传入的对应字段。
pub(crate) fn check_tick(
    v: &LifeViews<'_>,
    player: u64,
    dt_ms: u32,
    mut env: Surroundings,
    plans: &mut LifePlans,
) -> Result<Part, Reject> {
    if let Some(limits) = v.diet.limits(player) {
        env.regen = limits.regen_allowed;
        env.fast_regen = limits.fast_regen;
        env.starving = limits.starving;
    }
    vitals(v, player, Op::Tick { dt_ms, env }, plans)
}

pub(crate) fn check_elapse(
    v: &LifeViews<'_>,
    player: u64,
    dt_ms: u32,
    mut activity: Activity,
    plans: &mut LifePlans,
) -> Result<Part, Reject> {
    let healed: u32 = plans.vitals.iter().map(|p| p.outcome.healed).sum();
    activity.healed = activity.healed.saturating_add(healed);
    activity.damage_taken = activity.damage_taken.saturating_add(non_starve_hits(plans));
    diet(
        v,
        player,
        DietOp::Advance {
            dt_ms: u64::from(dt_ms),
            activity,
        },
        plans,
    )
}
