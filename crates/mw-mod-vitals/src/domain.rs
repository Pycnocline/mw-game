//! `Domain` 实现：核对意图并在暂存差量上叠加。

use crate::run::run;
use crate::{Intent, Plan, VitalsRead, VitalsStage, VITALS_ID};
use mw_runtime::{Checked, Domain, Ledger, Pin, Reject, Scope, ScopeKey};

/// 体征域。视图是 `dyn VitalsRead`，差量是 [`VitalsStage`]。
pub struct VitalsDomain;

/// 玩家号对应的作用域。
pub fn scope(player: u64) -> Scope {
    Scope {
        domain: VITALS_ID,
        key: ScopeKey::Player(player),
    }
}

impl Domain for VitalsDomain {
    const ID: &'static str = VITALS_ID;
    type Intent = Intent;
    type Plan = Plan;
    type View = dyn VitalsRead;
    type Stage = VitalsStage;

    fn check(view: &dyn VitalsRead, intent: &Intent) -> Result<Checked<Plan>, Reject> {
        let mut trial = *view.rec(intent.player).ok_or(Reject::Missing)?;
        let rev = view.rev(intent.player);
        if let Some(expected) = intent.expect_rev.filter(|&e| e != rev) {
            return Err(Reject::Stale {
                scope: scope(intent.player),
                expected,
                actual: rev,
            });
        }
        let outcome = run(view.config(), intent.player, &mut trial, &intent.op)?;
        let pin = Pin {
            scope: scope(intent.player),
            rev,
        };
        Ok(Checked {
            plan: Plan {
                player: intent.player,
                op: intent.op,
                outcome,
            },
            reads: vec![pin],
            writes: vec![pin],
            ledger: Ledger::default(),
        })
    }

    fn apply(view: &dyn VitalsRead, stage: &mut VitalsStage, plan: &Plan) -> Result<(), Reject> {
        let base = view.rec(plan.player).ok_or(Reject::Missing)?;
        let mut rec = stage.overlaid(plan.player, base);
        run(view.config(), plan.player, &mut rec, &plan.op)?;
        stage.record(plan.player, rec);
        Ok(())
    }
}
