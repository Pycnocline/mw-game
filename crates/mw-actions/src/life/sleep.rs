//! 睡觉：玩家（绑定个人重生点与床）→ 地形（核对是床）→ 环境（仅全员入睡时跳夜）。
//!
//! 谁算「全员入睡」由宿主判断，经 `all_asleep` 传入；为真时跳夜必须成立
//! （例如白天不能跳），否则整条拒绝，绑定也不生效。

use super::{LifePlans, LifeViews};
use crate::base::player_ops::{player_part, Book};
use crate::reach::{check_aim_shaped, terrain_sight, Sight};
use crate::table::TERRAIN;
use crate::Part;
use mw_mod_environment::{EnvironmentDomain, Intent, Op as EnvOp, ENVIRONMENT_ID};
use mw_mod_player::Op;
use mw_mod_terrain::{chunk_of, TERRAIN_ID};
use mw_runtime::action::{Domain, Ledger, Pin, Reject, Scope, ScopeKey};
use mw_sandbox::bed::BED_BLOCK;

pub(crate) fn guard(v: &LifeViews<'_>, player: u64, bed: [i32; 3]) -> Result<(), Reject> {
    v.alive(player)?;
    let eye = v.base.eye(player).ok_or(Reject::Missing)?;
    let aimed = [bed];
    let boxes = terrain_sight(v.base.terrain, &aimed);
    check_aim_shaped(eye, bed, Sight::Block, &boxes)
}

pub(crate) fn check_player(
    v: &LifeViews<'_>,
    player: u64,
    bed: [i32; 3],
    plans: &mut LifePlans,
) -> Result<Part, Reject> {
    // 重生在床顶中心。
    let pos = [
        f64::from(bed[0]) + 0.5,
        f64::from(bed[1]) + 1.0,
        f64::from(bed[2]) + 0.5,
    ];
    let bind = Op::BindRespawn {
        pos,
        bed: Some(bed),
    };
    player_part(&v.base, player, vec![(bind, Book::Keep)], &mut plans.base)
}

pub(crate) fn check_terrain(v: &LifeViews<'_>, bed: [i32; 3]) -> Result<Part, Reject> {
    let block = v.base.terrain.block(bed).ok_or(Reject::Missing)?;
    if v.base.terrain.block_id(BED_BLOCK) != Some(block) {
        return Err(Reject::Invalid("目标不是床"));
    }
    let chunk = chunk_of(bed);
    let rev = v.base.terrain.chunk_rev(chunk).ok_or(Reject::Missing)?;
    let scope = Scope {
        domain: TERRAIN_ID,
        key: ScopeKey::Chunk(chunk),
    };
    Ok(Part {
        domain: TERRAIN,
        reads: vec![Pin { scope, rev }],
        writes: Vec::new(),
        ledger: Ledger::default(),
    })
}

pub(crate) fn check_env(
    v: &LifeViews<'_>,
    all_asleep: bool,
    plans: &mut LifePlans,
) -> Result<Part, Reject> {
    if !all_asleep {
        return Ok(Part {
            domain: ENVIRONMENT_ID,
            reads: Vec::new(),
            writes: Vec::new(),
            ledger: Ledger::default(),
        });
    }
    let intent = Intent {
        op: EnvOp::SkipNight,
        expect_rev: None,
    };
    let checked = EnvironmentDomain::check(v.env, &intent)?;
    plans.env.push(checked.plan.clone());
    Ok(Part::of::<EnvironmentDomain>(&checked))
}
