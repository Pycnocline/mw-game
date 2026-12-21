//! 容器域：意图、计划与 `check` / `apply`。玩家一侧的账与容量不在这里。

use crate::furnace;
use crate::ops::{self, Limit};
use crate::{
    ContainersRead, ContainersStage, Dir, Intent, Kind, Plan, Slot, Write, CONTAINERS_ID, MAX_SLOTS,
};
use mw_runtime::action::{Checked, Domain, Ledger, Pin, Place, Reject, ResKey, Scope, ScopeKey};

/// 容器域。
pub struct ContainersDomain;

fn scope(pos: [i32; 3]) -> Scope {
    Scope {
        domain: CONTAINERS_ID,
        key: ScopeKey::Block(pos),
    }
}

/// 有效镜像：视图加本组已暂存差量。`None` 表示该坐标没有容器。
fn image(view: &dyn ContainersRead, stage: &ContainersStage, pos: [i32; 3]) -> Option<Vec<Slot>> {
    match stage.write(pos) {
        Some(Write::Remove | Write::Disposal(_)) => None,
        Some(Write::Image(slots) | Write::Furnace(slots)) => Some(slots.clone()),
        None => view.chest(pos).map(|c| c.keyed()),
    }
}

/// 在有效镜像上执行计划，返回新写入与本域账行。核对与应用共用，所以两处结论一致。
fn run(
    view: &dyn ContainersRead,
    stage: &ContainersStage,
    plan: &Plan,
) -> Result<(Write, Vec<(ResKey, i64)>), Reject> {
    // 抽屉柜每格容量独立于物品堆叠上限。
    let cap = plan_pos(plan)
        .and_then(|p| view.chest(p))
        .and_then(|c| c.slot_cap());
    let max = |k: &ResKey| view.max_stack(&k.item).map(|top| cap.unwrap_or(top));
    let max: Limit<'_> = &max;
    match plan {
        Plan::Create {
            pos,
            slots,
            furnace,
        } => {
            if image(view, stage, *pos).is_some() {
                return Err(Reject::Invalid("容器已存在"));
            }
            // 同一组里先清掉熔炉再原地建箱，提交时会把旧燃烧状态带过去。
            if view.chest(*pos).is_some_and(|c| c.is_furnace()) {
                return Err(Reject::Conflict);
            }
            let empty = vec![None; *slots as usize];
            let write = if *furnace {
                Write::Furnace(empty)
            } else {
                Write::Image(empty)
            };
            Ok((write, Vec::new()))
        }
        Plan::Clear { pos, .. } => {
            let img = image(view, stage, *pos).ok_or(Reject::Missing)?;
            let rows = img
                .into_iter()
                .flatten()
                .map(|(k, n)| (k, -i64::from(n)))
                .collect();
            Ok((Write::Remove, rows))
        }
        Plan::Transfer {
            pos,
            slot,
            count,
            dir,
            key,
        } => {
            let mut img = image(view, stage, *pos).ok_or(Reject::Missing)?;
            if view.chest(*pos).is_some_and(|c| c.is_furnace()) {
                furnace::admit(*slot, *dir, key)?;
            }
            ops::transfer(&mut img, *slot, *count, *dir, key, max)?;
            one_kind_per_slot(cap, &img)?;
            let n = i64::from(*count);
            let delta = if *dir == Dir::ToPlayer { -n } else { n };
            Ok((Write::Image(img), vec![(key.clone(), delta)]))
        }
        Plan::Swap {
            pos,
            slot,
            from,
            to,
        } => {
            let mut img = image(view, stage, *pos).ok_or(Reject::Missing)?;
            if view.chest(*pos).is_some_and(|c| c.is_furnace()) {
                furnace::admit_swap(*slot, from, to)?;
            }
            ops::swap(&mut img, *slot, from, to, max)?;
            one_kind_per_slot(cap, &img)?;
            let mut rows: Vec<(ResKey, i64)> = Vec::new();
            for (stack, sign) in [(from, -1i64), (to, 1)] {
                if let Some((k, n)) = stack {
                    rows.push((k.clone(), sign * i64::from(*n)));
                }
            }
            Ok((Write::Image(img), rows))
        }
        Plan::Put { pos, stacks } => {
            let mut img = image(view, stage, *pos).ok_or(Reject::Missing)?;
            if view.chest(*pos).is_some_and(|c| c.is_furnace()) {
                return Err(Reject::Invalid("熔炉不接收整批放入"));
            }
            ops::put(&mut img, stacks, max)?;
            one_kind_per_slot(cap, &img)?;
            let rows = stacks.iter().map(|(k, n)| (k.clone(), i64::from(*n)));
            Ok((Write::Image(img), rows.collect()))
        }
    }
}

/// 抽屉柜（有格容量覆盖值）一种物品只占一格；普通箱子不限。
fn one_kind_per_slot(cap: Option<u32>, img: &[Slot]) -> Result<(), Reject> {
    if cap.is_none() {
        return Ok(());
    }
    let mut seen: Vec<&ResKey> = Vec::new();
    for (k, _) in img.iter().flatten() {
        if seen.contains(&k) {
            return Err(Reject::Invalid("抽屉柜里一种物品只占一格"));
        }
        seen.push(k);
    }
    Ok(())
}

fn plan_pos(plan: &Plan) -> Option<[i32; 3]> {
    match plan {
        Plan::Create { .. } => None,
        Plan::Clear { pos, .. }
        | Plan::Transfer { pos, .. }
        | Plan::Swap { pos, .. }
        | Plan::Put { pos, .. } => Some(*pos),
    }
}

fn plan_of(
    view: &dyn ContainersRead,
    intent: &Intent,
) -> Result<(Plan, [i32; 3], Option<u64>), Reject> {
    Ok(match intent {
        Intent::Create { pos, slots, kind } => {
            if !(1..=MAX_SLOTS).contains(slots) {
                return Err(Reject::Invalid("格数须在 1 至 1024 之间"));
            }
            let furnace = *kind == Kind::Furnace;
            if furnace && *slots as usize != furnace::FURNACE_SLOTS {
                return Err(Reject::Invalid("熔炉固定四格"));
            }
            let plan = Plan::Create {
                pos: *pos,
                slots: *slots,
                furnace,
            };
            (plan, *pos, None)
        }
        Intent::Clear { pos, expect } => {
            let contents = view
                .chest(*pos)
                .map(|c| c.keyed())
                .unwrap_or_default()
                .into_iter()
                .enumerate()
                .filter_map(|(i, s)| s.map(|(k, n)| (i as u32, k, n)))
                .collect();
            (
                Plan::Clear {
                    pos: *pos,
                    contents,
                },
                *pos,
                *expect,
            )
        }
        Intent::Transfer {
            pos,
            slot,
            count,
            dir,
            key,
            expect,
        } => {
            let plan = Plan::Transfer {
                pos: *pos,
                slot: *slot,
                count: *count,
                dir: *dir,
                key: ResKey::new(key.item.clone(), key.data.clone()),
            };
            (plan, *pos, *expect)
        }
        Intent::Swap {
            pos,
            slot,
            from,
            to,
            expect,
        } => {
            let norm = |s: &Option<(ResKey, u32)>| {
                s.as_ref()
                    .map(|(k, n)| (ResKey::new(k.item.clone(), k.data.clone()), *n))
            };
            let plan = Plan::Swap {
                pos: *pos,
                slot: *slot,
                from: norm(from),
                to: norm(to),
            };
            (plan, *pos, *expect)
        }
        Intent::Put {
            pos,
            stacks,
            expect,
        } => {
            let norm = |(k, n): &(ResKey, u32)| (ResKey::new(k.item.clone(), k.data.clone()), *n);
            let plan = Plan::Put {
                pos: *pos,
                stacks: stacks.iter().map(norm).collect(),
            };
            (plan, *pos, *expect)
        }
    })
}

impl Domain for ContainersDomain {
    const ID: &'static str = CONTAINERS_ID;
    type Intent = Intent;
    type Plan = Plan;
    type View = dyn ContainersRead;
    type Stage = ContainersStage;

    fn check(view: &Self::View, intent: &Self::Intent) -> Result<Checked<Plan>, Reject> {
        let (plan, pos, expect) = plan_of(view, intent)?;
        let actual = view.rev(pos);
        if let Some(expected) = expect.filter(|e| *e != actual) {
            return Err(Reject::Stale {
                scope: scope(pos),
                expected,
                actual,
            });
        }
        let (_, rows) = run(view, &ContainersStage::default(), &plan)?;
        let pin = Pin {
            scope: scope(pos),
            rev: actual,
        };
        let mut ledger = Ledger::default();
        for (key, delta) in rows {
            ledger.push(key, Place::Container(pos), delta);
        }
        let reads = if matches!(plan, Plan::Create { .. }) {
            Vec::new()
        } else {
            vec![pin]
        };
        Ok(Checked {
            plan,
            reads,
            writes: vec![pin],
            ledger,
        })
    }

    fn apply(view: &Self::View, stage: &mut Self::Stage, plan: &Plan) -> Result<(), Reject> {
        let (write, _) = run(view, stage, plan)?;
        if let Plan::Clear { pos, contents } = plan {
            // 本组里更早的操作已改过内容时，编排层拿到的内容不再准确，整组拒绝。
            let now = image(view, stage, *pos).ok_or(Reject::Missing)?;
            let seen: Vec<_> = now
                .into_iter()
                .enumerate()
                .filter_map(|(i, s)| s.map(|(k, n)| (i as u32, k, n)))
                .collect();
            if &seen != contents {
                return Err(Reject::Conflict);
            }
        }
        let pos = match plan {
            Plan::Create { pos, .. } | Plan::Clear { pos, .. } => *pos,
            Plan::Transfer { pos, .. } | Plan::Put { pos, .. } | Plan::Swap { pos, .. } => *pos,
        };
        stage.put(pos, write);
        Ok(())
    }
}
