//! 开门：地形一次改上下两格。区块缺失（含跨区另一半）按 `Missing` 拒绝，由宿主稍后重试。

use super::{LifePlans, LifeViews};
use crate::reach::{check_aim, Sight};
use crate::Part;
use mw_mod_terrain::{Intent, TerrainDomain};
use mw_runtime::action::{Domain, Reject};

/// 触达与视线：瞄着上半或下半任一格都行，两半在视线里都按实心看，开着的门也能再点。
pub(crate) fn guard(v: &LifeViews<'_>, player: u64, lower: [i32; 3]) -> Result<(), Reject> {
    v.alive(player)?;
    let eye = v.base.eye(player).ok_or(Reject::Missing)?;
    let mut upper = lower;
    upper[1] = upper[1].checked_add(1).ok_or(Reject::Invalid("坐标越界"))?;
    let solid = |p: [i32; 3]| p == lower || p == upper || v.base.terrain.occludes(p);
    check_aim(eye, lower, Sight::Block, &solid)
        .or_else(|_| check_aim(eye, upper, Sight::Block, &solid))
}

pub(crate) fn check_terrain(
    v: &LifeViews<'_>,
    lower: [i32; 3],
    plans: &mut LifePlans,
) -> Result<Part, Reject> {
    let intent = Intent::DoorToggle {
        lower,
        expect: None,
    };
    let checked = TerrainDomain::check(v.base.terrain, &intent)?;
    plans.base.terrain = Some(checked.plan.clone());
    Ok(Part::of::<TerrainDomain>(&checked))
}
