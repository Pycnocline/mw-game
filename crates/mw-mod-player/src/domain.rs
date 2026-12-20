//! `Domain` 实现：核对意图并在暂存差量上叠加。

use crate::ops::run_op;
use crate::{Intent, Op, PlayerRead, PlayerStage, PLAYER_ID};
use mw_runtime::{Checked, Domain, Pin, Reject, Scope, ScopeKey};

/// 玩家域的计划：已核对的玩家与操作，纯数据。
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    /// 玩家号。
    pub player: u64,
    /// 操作。
    pub op: Op,
}

/// 玩家域。视图是 `dyn PlayerRead`，差量是 [`PlayerStage`]。
pub struct PlayerDomain;

/// 玩家号对应的作用域。
pub fn scope(player: u64) -> Scope {
    Scope {
        domain: PLAYER_ID,
        key: ScopeKey::Player(player),
    }
}

impl Domain for PlayerDomain {
    const ID: &'static str = PLAYER_ID;
    type Intent = Intent;
    type Plan = Plan;
    type View = dyn PlayerRead;
    type Stage = PlayerStage;

    fn check(view: &dyn PlayerRead, intent: &Intent) -> Result<Checked<Plan>, Reject> {
        let core = view.core(intent.player).ok_or(Reject::Missing)?;
        let rev = view.rev(intent.player);
        if let Some(expected) = intent.expect_rev.filter(|&e| e != rev) {
            return Err(Reject::Stale {
                scope: scope(intent.player),
                expected,
                actual: rev,
            });
        }
        let mut trial = core.clone();
        let ledger = run_op(
            (view.registry(), view.recipes()),
            &mut trial,
            intent.player,
            &intent.op,
        )?;
        let pin = Pin {
            scope: scope(intent.player),
            rev,
        };
        Ok(Checked {
            plan: Plan {
                player: intent.player,
                op: intent.op.clone(),
            },
            reads: vec![pin],
            writes: vec![pin],
            ledger,
        })
    }

    fn apply(view: &dyn PlayerRead, stage: &mut PlayerStage, plan: &Plan) -> Result<(), Reject> {
        let reg = view.registry();
        let base = view.core(plan.player).ok_or(Reject::Missing)?;
        let before = stage.overlaid(reg, base, plan.player);
        let mut after = before.clone();
        run_op((reg, view.recipes()), &mut after, plan.player, &plan.op)?;
        stage.record(reg, plan.player, &before, &after);
        Ok(())
    }
}
