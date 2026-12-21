//! 按表驱动吸取：守卫 → 掉落域检查 → 容器域检查 → 合并核对 → 应用。

use super::VacuumRequest;
use crate::base::{BasePlans, BaseStages, BaseViews};
use crate::{merge_allowed, Outcome, Part};
use mw_mod_containers::{ContainersDomain, Intent as BoxIntent};
use mw_mod_drops::{DropsDomain, Intent as DropIntent};
use mw_runtime::action::{Domain, Reject, ResKey};

/// 回执首字节。
pub const RECEIPT: u8 = 18;

/// 执行一次吸取请求。任何一步拒绝都返回 `Err`，此时没有任何状态被改动。
pub fn run_vacuum(
    views: &BaseViews<'_>,
    req: &VacuumRequest,
) -> Result<Outcome<BaseStages>, Reject> {
    let pile = views.drops.get(req.drop_id).ok_or(Reject::Missing)?;
    guard(views, req, &pile.key, pile.pos)?;
    let take = fit(views, req.chest, &pile.key, pile.count)?;

    let mut plans = BasePlans::default();
    let drops = DropsDomain::check(
        views.drops,
        &DropIntent::Take {
            id: req.drop_id,
            max: take,
            expect: None,
        },
    )?;
    plans.drops = Some(drops.plan.clone());
    let put = BoxIntent::Put {
        pos: req.chest,
        stacks: vec![(pile.key.clone(), take)],
        expect: None,
    };
    let boxes = ContainersDomain::check(views.containers, &put)?;
    plans.containers = Some(boxes.plan.clone());
    let parts = vec![
        Part::of::<DropsDomain>(&drops),
        Part::of::<ContainersDomain>(&boxes),
    ];
    let merged = merge_allowed(&[], parts, &req.expect, views)?;

    let mut stages = BaseStages::default();
    DropsDomain::apply(views.drops, &mut stages.drops, &drops.plan)?;
    ContainersDomain::apply(views.containers, &mut stages.containers, &boxes.plan)?;
    let mut output = vec![RECEIPT];
    output.extend(take.to_le_bytes());
    output.extend(req.drop_id.to_le_bytes());
    Ok(Outcome {
        stages,
        ledger: merged.ledger,
        pins: merged.pins,
        touched: merged.touched,
        output,
        handoff: None,
    })
}

/// 提交通过核对的差量：先掉落域，再容器域，与应用顺序一致。
pub fn commit_vacuum(
    stages: BaseStages,
    drops: &mut mw_mod_drops::DropsSystem,
    containers: &mut mw_mod_containers::Containers,
    now_ms: u64,
) {
    mw_mod_drops::commit(drops, stages.drops, now_ms);
    mw_mod_containers::commit(containers, stages.containers, now_ms);
}

/// 箱子是普通容器、掉落在范围内且名单卡放行。
fn guard(v: &BaseViews<'_>, req: &VacuumRequest, key: &ResKey, at: [f32; 3]) -> Result<(), Reject> {
    let chest = v.containers.chest(req.chest).ok_or(Reject::Missing)?;
    if chest.is_furnace() {
        return Err(Reject::Invalid("熔炉不能吸物"));
    }
    let near = (0..3)
        .all(|i| (at[i].floor() as i64 - i64::from(req.chest[i])).abs() <= i64::from(req.range));
    if !near {
        return Err(Reject::OutOfReach);
    }
    if let Some(allow) = &req.allow {
        if !allow.iter().any(|name| name == &key.item) {
            return Err(Reject::Invalid("名单卡不放行"));
        }
    }
    Ok(())
}

/// 箱子对这种物品还放得下多少，取与整堆的较小者；一件也放不下拒绝。
fn fit(v: &BaseViews<'_>, chest: [i32; 3], key: &ResKey, count: u32) -> Result<u32, Reject> {
    let top = v
        .containers
        .max_stack(&key.item)
        .ok_or(Reject::Invalid("物品未登记"))?;
    let slots = v.containers.chest(chest).ok_or(Reject::Missing)?.keyed();
    let room: u64 = slots
        .iter()
        .map(|s| match s {
            Some((k, have)) if k == key => u64::from(top.saturating_sub(*have)),
            Some(_) => 0,
            None => u64::from(top),
        })
        .sum();
    let take = u32::try_from(room.min(u64::from(count))).unwrap_or(u32::MAX);
    if take == 0 {
        return Err(Reject::NoSpace {
            key: key.clone(),
            short: count,
        });
    }
    Ok(take)
}
