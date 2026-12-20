//! `Domain` 实现：核对意图并在暂存差量上叠加。

use crate::ops::run_op;
use crate::{ActorsRead, ActorsStage, Intent, Op, ACTORS_ID};
use mw_runtime::{Checked, Domain, Ledger, Pin, Reject, Scope, ScopeKey};

/// 生物域。视图是 `dyn ActorsRead`，差量是 [`ActorsStage`]，计划即操作本身。
pub struct ActorsDomain;

/// 整个域的作用域。
pub fn whole() -> Scope {
    Scope::whole(ACTORS_ID)
}

/// 单个实体的作用域。
pub fn entity(id: u64) -> Scope {
    Scope {
        domain: ACTORS_ID,
        key: ScopeKey::Entity(id),
    }
}

impl Domain for ActorsDomain {
    const ID: &'static str = ACTORS_ID;
    type Intent = Intent;
    type Plan = Op;
    type View = dyn ActorsRead;
    type Stage = ActorsStage;

    /// 只做廉价核对，不复制台账；生物域不涉及守恒物品，账为空。
    fn check(view: &dyn ActorsRead, intent: &Intent) -> Result<Checked<Op>, Reject> {
        let pin = match &intent.op {
            Op::Despawn { id } | Op::SetPose { id, .. } | Op::SetNextTurn { id, .. } => {
                view.book().get(*id).ok_or(Reject::Missing)?;
                Pin {
                    scope: entity(*id),
                    rev: view.entity_rev(*id),
                }
            }
            op => {
                match op {
                    Op::Spawn { kind, .. } | Op::SpawnWith { kind, .. } => {
                        let h = view.names().handle(kind).ok_or(Reject::Missing)?;
                        view.specs().get(&h).ok_or(Reject::Missing)?;
                    }
                    Op::Advance { until_ms, .. } if *until_ms < view.clock_ms() => {
                        return Err(Reject::Invalid("推进目标早于当前时刻"));
                    }
                    _ => {}
                }
                Pin {
                    scope: whole(),
                    rev: view.rev(),
                }
            }
        };
        if let Some(expected) = intent.expect_rev.filter(|&e| e != pin.rev) {
            return Err(Reject::Stale {
                scope: pin.scope,
                expected,
                actual: pin.rev,
            });
        }
        Ok(Checked {
            plan: intent.op.clone(),
            reads: vec![pin],
            writes: vec![pin],
            ledger: Ledger::default(),
        })
    }

    fn apply(view: &dyn ActorsRead, stage: &mut ActorsStage, plan: &Op) -> Result<(), Reject> {
        let (mut book, mut clock) = stage
            .after
            .clone()
            .unwrap_or_else(|| (view.book().clone(), view.clock_ms()));
        let events = run_op(view, &mut book, &mut clock, plan)?;
        stage.after = Some((book, clock));
        stage.events.extend(events);
        Ok(())
    }
}
