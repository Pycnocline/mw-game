//! 工厂域：`check` 按空位截断并记账，`apply` 在已暂存差量上叠加。

use crate::{
    parse_recipe, Applied, FactoryOp, FactoryRead, FactoryStage, Intent, Kind, FACTORY_ID, USE_ITEM,
};
use mw_runtime::action::{Checked, Domain, Ledger, Pin, Place, Reject, ResKey, Scope};

/// 核对后的计划：已按空位截断的操作。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    /// 操作，`n` 是实际件数。
    pub op: FactoryOp,
}

/// 工厂域。
pub struct FactoryDomain;

fn scope() -> Scope {
    Scope::whole(FACTORY_ID)
}

/// 视图加已暂存差量之后，还能做多少件。
fn available(view: &dyn FactoryRead, stage: &FactoryStage, op: &FactoryOp) -> Result<u32, Reject> {
    let room = view
        .room(op.kind, op.pos, &op.item)
        .ok_or(Reject::Missing)?;
    Ok(room.saturating_sub(stage.staged(op.kind, op.pos, &op.item)))
}

fn plan_of(view: &dyn FactoryRead, stage: &FactoryStage, op: &FactoryOp) -> Result<Plan, Reject> {
    if op.n == 0 {
        return Err(Reject::Invalid("数量须为正"));
    }
    if op.kind == Kind::Use {
        if !view.usable(op.pos) {
            return Err(Reject::Missing);
        }
        return Ok(Plan {
            op: FactoryOp {
                n: 1,
                item: USE_ITEM.to_owned(),
                ..op.clone()
            },
        });
    }
    if op.kind == Kind::Upgrade {
        // 手持物与档位由 `mw-actions` 核对；这里只认那里确有一台机器。
        view.machine_block(op.pos).ok_or(Reject::Missing)?;
        return Ok(Plan {
            op: FactoryOp { n: 1, ..op.clone() },
        });
    }
    if op.kind == Kind::Configure {
        if !view.configurable(op.pos, &op.item) {
            return Err(Reject::Missing);
        }
        return Ok(Plan {
            op: FactoryOp { n: 1, ..op.clone() },
        });
    }
    if op.kind == Kind::Choose {
        let choice = parse_recipe(&op.item).ok_or(Reject::Invalid("配方编码不对"))?;
        if !view.offers(op.pos, choice) {
            return Err(Reject::Missing);
        }
        return Ok(Plan {
            op: FactoryOp { n: 1, ..op.clone() },
        });
    }
    let n = op.n.min(available(view, stage, op)?);
    if n == 0 {
        return Err(Reject::NoSpace {
            key: ResKey::plain(op.item.clone()),
            short: op.n,
        });
    }
    Ok(Plan {
        op: FactoryOp { n, ..op.clone() },
    })
}

/// 在借用的视图上核对意图。
///
/// [`Domain::check`] 的视图类型是 `dyn FactoryRead + 'static`，借着工厂状态的视图过不了；
/// 宿主用本函数，语义完全相同。
pub fn check_in(view: &dyn FactoryRead, intent: &Intent) -> Result<Checked<Plan>, Reject> {
    let actual = view.rev();
    if let Some(expected) = intent.expect_rev {
        if expected != actual {
            return Err(Reject::Stale {
                scope: scope(),
                expected,
                actual,
            });
        }
    }
    let plan = plan_of(view, &FactoryStage::default(), &intent.op)?;
    let n = i64::from(plan.op.n);
    let delta = if matches!(plan.op.kind, Kind::Take | Kind::Withdraw) {
        -n
    } else {
        n
    };
    let mut ledger = Ledger::default();
    // 选配方、使用方块与设置管件不动库存，不记账。
    if !matches!(
        plan.op.kind,
        Kind::Choose | Kind::Use | Kind::Configure | Kind::Upgrade
    ) {
        ledger.push(
            ResKey::plain(plan.op.item.clone()),
            Place::Machine(plan.op.pos),
            delta,
        );
    }
    let pin = Pin {
        scope: scope(),
        rev: actual,
    };
    Ok(Checked {
        plan,
        reads: vec![pin],
        writes: vec![pin],
        ledger,
    })
}

/// 在借用的视图和已暂存差量上叠加计划，语义同 [`Domain::apply`]，用途同 [`check_in`]。
pub fn apply_in(
    view: &dyn FactoryRead,
    stage: &mut FactoryStage,
    plan: &Plan,
) -> Result<(), Reject> {
    // 叠加时按已暂存的差量重新核对空位：同一组里前一步占了位，后一步看得到。
    let again = plan_of(view, stage, &plan.op)?;
    if again.op.n != plan.op.n {
        return Err(Reject::Conflict);
    }
    stage.ops.push(Applied { op: again.op });
    Ok(())
}

impl Domain for FactoryDomain {
    const ID: &'static str = FACTORY_ID;
    type Intent = Intent;
    type Plan = Plan;
    type View = dyn FactoryRead;
    type Stage = FactoryStage;

    fn check(view: &dyn FactoryRead, intent: &Intent) -> Result<Checked<Plan>, Reject> {
        check_in(view, intent)
    }

    fn apply(view: &dyn FactoryRead, stage: &mut FactoryStage, plan: &Plan) -> Result<(), Reject> {
        apply_in(view, stage, plan)
    }
}
