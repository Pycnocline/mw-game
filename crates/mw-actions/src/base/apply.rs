//! 应用阶段：按域把计划叠加到暂存差量上。

use crate::base::{BasePlans, BaseStages, BaseViews};
use crate::table::{CONTAINERS, DROPS, PLAYER, TERRAIN};
use mw_mod_containers::ContainersDomain;
use mw_mod_drops::DropsDomain;
use mw_mod_player::PlayerDomain;
use mw_mod_terrain::TerrainDomain;
use mw_runtime::action::{Domain, Reject};

pub(crate) fn apply_domain(
    views: &BaseViews<'_>,
    domain: &'static str,
    plans: &BasePlans,
    stages: &mut BaseStages,
) -> Result<(), Reject> {
    match domain {
        PLAYER => {
            for plan in plans.player.iter().flatten() {
                PlayerDomain::apply(views.player, &mut stages.player, plan)?;
            }
        }
        TERRAIN => {
            if let Some(plan) = &plans.terrain {
                TerrainDomain::apply(views.terrain, &mut stages.terrain, plan)?;
            }
        }
        CONTAINERS => {
            if let Some(plan) = &plans.disposal {
                stages.containers.set_disposal(plan.pos, plan.site.clone());
            }
            if let Some((pos, row)) = &plans.access {
                stages.containers.set_access(*pos, row.clone());
            }
            if let Some(plan) = &plans.containers {
                ContainersDomain::apply(views.containers, &mut stages.containers, plan)?;
            }
        }
        DROPS => {
            for plan in plans.drops.iter().chain(&plans.extra_drops) {
                DropsDomain::apply(views.drops, &mut stages.drops, plan)?;
            }
        }
        _ => return Err(Reject::Invalid("未知的域")),
    }
    Ok(())
}
