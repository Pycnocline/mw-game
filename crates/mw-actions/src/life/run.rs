//! 按生命与世界类操作表驱动各域：守卫 → 检查 → 合并核对 → 应用。

use super::table::{spec, CONTAINERS, DIET, ENVIRONMENT, PLAYER, TERRAIN, VITALS};
use super::{die, door, eat, output, sleep, vit};
use super::{LifeAction, LifePlans, LifeRequest, LifeStages, LifeViews};
use crate::{merge_allowed, Outcome, Part};
use mw_mod_containers::ContainersDomain;
use mw_mod_diet::DietDomain;
use mw_mod_environment::EnvironmentDomain;
use mw_mod_player::PlayerDomain;
use mw_mod_terrain::TerrainDomain;
use mw_mod_vitals::VitalsDomain;
use mw_runtime::action::{Domain, Reject};

/// 执行一次生命与世界类请求。任何一步拒绝都返回 `Err`，此时没有任何状态被改动。
/// 通过后由宿主按 [`super::commit_life`] 提交 `stages`。
pub fn run_life(views: &LifeViews<'_>, req: &LifeRequest) -> Result<Outcome<LifeStages>, Reject> {
    let table = spec(req.action.kind());
    guard(views, req)?;
    let mut plans = LifePlans::default();
    let mut parts = Vec::with_capacity(table.check.len());
    for &domain in table.check {
        parts.push(check(views, req, domain, &mut plans)?);
    }
    let merged = merge_allowed(table.allowed, parts, &req.expect, views)?;
    let mut stages = LifeStages::default();
    for &domain in table.apply {
        apply(views, domain, &plans, &mut stages)?;
    }
    Ok(Outcome {
        stages,
        ledger: merged.ledger,
        pins: merged.pins,
        touched: merged.touched,
        output: output::output(req, &plans),
        handoff: output::handoff(&plans),
    })
}

fn guard(v: &LifeViews<'_>, req: &LifeRequest) -> Result<(), Reject> {
    match req.action {
        LifeAction::Door { lower } => door::guard(v, req.player, lower),
        LifeAction::Sleep { bed, .. } => sleep::guard(v, req.player, bed),
        LifeAction::Eat { .. } => v.alive(req.player),
        _ => Ok(()),
    }
}

fn check(
    v: &LifeViews<'_>,
    req: &LifeRequest,
    domain: &'static str,
    plans: &mut LifePlans,
) -> Result<Part, Reject> {
    let who = req.player;
    match (domain, &req.action) {
        (TERRAIN, LifeAction::Door { lower }) => door::check_terrain(v, *lower, plans),
        (PLAYER, LifeAction::Sleep { bed, .. }) => sleep::check_player(v, who, *bed, plans),
        (TERRAIN, LifeAction::Sleep { bed, .. }) => sleep::check_terrain(v, *bed),
        (ENVIRONMENT, LifeAction::Sleep { all_asleep, .. }) => {
            sleep::check_env(v, *all_asleep, plans)
        }
        (VITALS, LifeAction::Die { seq }) => die::check_vitals(v, who, *seq, plans),
        (PLAYER, LifeAction::Die { .. }) => die::check_player(v, who, plans),
        (TERRAIN, LifeAction::Die { .. }) => die::check_terrain(v, plans),
        (CONTAINERS, LifeAction::Die { .. }) => die::check_containers(v, plans),
        (DIET, LifeAction::Eat { slot }) => eat::check_diet(v, who, *slot, plans),
        (PLAYER, LifeAction::Eat { slot }) => eat::check_player(v, who, *slot, plans),
        (VITALS, LifeAction::Damage { amount, cause }) => {
            vit::check_damage(v, who, *amount, *cause, plans)
        }
        (DIET, LifeAction::Damage { .. }) => vit::check_damage_diet(v, who, plans),
        (VITALS, LifeAction::Tick { dt_ms, env, .. }) => {
            vit::check_tick(v, who, *dt_ms, *env, plans)
        }
        (
            DIET,
            LifeAction::Tick {
                dt_ms, activity, ..
            },
        ) => vit::check_elapse(v, who, *dt_ms, *activity, plans),
        _ => Err(Reject::Invalid("操作表与接线不符")),
    }
}

fn apply(
    v: &LifeViews<'_>,
    domain: &'static str,
    plans: &LifePlans,
    stages: &mut LifeStages,
) -> Result<(), Reject> {
    match domain {
        PLAYER => {
            for plan in plans.base.player.iter().flatten() {
                PlayerDomain::apply(v.base.player, &mut stages.base.player, plan)?;
            }
        }
        TERRAIN => {
            if let Some(plan) = &plans.base.terrain {
                TerrainDomain::apply(v.base.terrain, &mut stages.base.terrain, plan)?;
            }
        }
        CONTAINERS => {
            for plan in &plans.boxes {
                ContainersDomain::apply(v.base.containers, &mut stages.base.containers, plan)?;
            }
        }
        VITALS => {
            for plan in &plans.vitals {
                VitalsDomain::apply(v.vitals, &mut stages.vitals, plan)?;
            }
        }
        DIET => {
            for plan in &plans.diet {
                DietDomain::apply(v.diet, &mut stages.diet, plan)?;
            }
        }
        ENVIRONMENT => {
            for op in &plans.env {
                EnvironmentDomain::apply(v.env, &mut stages.env, op)?;
            }
        }
        _ => return Err(Reject::Invalid("未知的域")),
    }
    Ok(())
}
