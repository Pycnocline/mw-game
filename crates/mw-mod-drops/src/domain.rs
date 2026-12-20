//! 掉落物域：意图核对与在暂存差量上叠加。玩家一侧的距离与容量不在这里。

use crate::stage::Spawned;
use crate::{DropsRead, DropsStage, Intent, Plan, DROPS_ID};
use mw_runtime::action::{Checked, Domain, Ledger, Pin, Place, Reject, ResKey, Scope, ScopeKey};

/// 掉落物域。
pub struct DropsDomain;

fn scope() -> Scope {
    Scope {
        domain: DROPS_ID,
        key: ScopeKey::Whole,
    }
}

fn plan_of(view: &dyn DropsRead, intent: &Intent) -> Result<Plan, Reject> {
    let norm = |k: &ResKey| ResKey::new(k.item.clone(), k.data.clone());
    let finite = |v: &[f32; 3]| v.iter().all(|x| x.is_finite());
    match intent {
        Intent::Spawn {
            pos,
            vel,
            key,
            count,
            delay_ms,
        } => {
            let max = view
                .max_stack(&key.item)
                .ok_or(Reject::Invalid("物品未登记"))?;
            if *count == 0 || *count > max || !finite(pos) || !finite(vel) {
                return Err(Reject::Invalid("生成件数须在 1 至堆叠上限之间且位置有限"));
            }
            Ok(Plan::Spawn {
                pos: *pos,
                vel: *vel,
                key: norm(key),
                count: *count,
                delay_ms: *delay_ms,
                scatter: false,
                piles: 1,
            })
        }
        Intent::Scatter {
            pos,
            key,
            count,
            delay_ms,
        } => {
            let max = view
                .max_stack(&key.item)
                .ok_or(Reject::Invalid("物品未登记"))?;
            if *count == 0 || !finite(pos) {
                return Err(Reject::Invalid("撒落件数须大于 0 且位置有限"));
            }
            Ok(Plan::Spawn {
                pos: *pos,
                vel: [0.0; 3],
                key: norm(key),
                count: *count,
                delay_ms: *delay_ms,
                scatter: true,
                piles: count.div_ceil(max.max(1)),
            })
        }
        Intent::Take { id, max, .. } => {
            if *max == 0 {
                return Err(Reject::Invalid("取走上限必须大于 0"));
            }
            let d = view.get(*id).ok_or(Reject::Missing)?;
            if d.delay_ms > 0 {
                return Err(Reject::Invalid("拾取冷却中"));
            }
            Ok(Plan::Take {
                id: *id,
                key: d.key,
                count: d.count.min(*max),
            })
        }
    }
}

impl Domain for DropsDomain {
    const ID: &'static str = DROPS_ID;
    type Intent = Intent;
    type Plan = Plan;
    type View = dyn DropsRead;
    type Stage = DropsStage;

    fn check(view: &Self::View, intent: &Self::Intent) -> Result<Checked<Plan>, Reject> {
        let actual = view.rev();
        if let Intent::Take {
            expect: Some(expected),
            ..
        } = intent
        {
            if *expected != actual {
                return Err(Reject::Stale {
                    scope: scope(),
                    expected: *expected,
                    actual,
                });
            }
        }
        let plan = plan_of(view, intent)?;
        let mut ledger = Ledger::default();
        let mut reads = Vec::new();
        match &plan {
            Plan::Spawn {
                key, count, piles, ..
            } => {
                if *piles > view.room() {
                    return Err(Reject::Invalid("地面掉落已满"));
                }
                let n = i64::from(*count);
                ledger.push(
                    key.clone(),
                    Place::Mint(mw_runtime::action::Reason::Spawn),
                    -n,
                );
                ledger.push(key.clone(), Place::Ground(0), n);
            }
            Plan::Take { id, key, count } => {
                ledger.push(key.clone(), Place::Ground(*id), -i64::from(*count));
                reads.push(Pin {
                    scope: scope(),
                    rev: actual,
                });
            }
        }
        let writes = vec![Pin {
            scope: scope(),
            rev: actual,
        }];
        Ok(Checked {
            plan,
            reads,
            writes,
            ledger,
        })
    }

    fn apply(view: &Self::View, stage: &mut Self::Stage, plan: &Plan) -> Result<(), Reject> {
        match plan {
            Plan::Spawn {
                pos,
                vel,
                key,
                count,
                delay_ms,
                scatter,
                piles,
            } => {
                if u64::from(stage.piles()) + u64::from(*piles) > u64::from(view.room()) {
                    return Err(Reject::Invalid("地面掉落已满"));
                }
                stage.push(Spawned {
                    pos: *pos,
                    vel: *vel,
                    key: key.clone(),
                    count: *count,
                    delay_ms: *delay_ms,
                    scatter: *scatter,
                    piles: *piles,
                });
            }
            Plan::Take { id, key, count } => {
                let now = view.get(*id).ok_or(Reject::Missing)?;
                if &now.key != key {
                    return Err(Reject::Conflict);
                }
                // 本组里更早的取走已减少余量时，以差量里的余量为准。
                let have = stage.remaining_of(*id).unwrap_or(now.count);
                let left = have.checked_sub(*count).ok_or(Reject::Conflict)?;
                stage.set_remaining(*id, left);
            }
        }
        Ok(())
    }
}
