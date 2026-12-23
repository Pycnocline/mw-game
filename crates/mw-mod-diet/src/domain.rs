//! `Domain` 实现：基础 `PlayerDiet` 上的薄层，不含厨房菜品。

use crate::{Act, DietRead, DietStage, Intent, Op, Plan, PlayerDiet, DIET_ID};
use mw_runtime::action::{Checked, Domain, Ledger, Pin, Reject, Scope, ScopeKey};

/// 饮食域，只写玩家的基础饮食状态。
pub struct DietDomain;

/// 玩家号对应的作用域。
pub fn scope(player: u64) -> Scope {
    Scope {
        domain: DIET_ID,
        key: ScopeKey::Player(player),
    }
}

fn run(diet: &mut PlayerDiet, act: &Act) -> Result<(), Reject> {
    match act {
        Act::Noop => {}
        Act::Elapse(ms) => diet.advance(*ms),
        Act::Exert(activity) => diet.exert(activity),
        Act::Advance { dt_ms, activity } => {
            diet.advance(*dt_ms);
            diet.exert(activity);
        }
        Act::Refill => diet.refill(),
        Act::Eat {
            key,
            satiety,
            saturation,
            always_edible,
            groups,
        } => {
            if !diet.eat_food(key, *satiety, *saturation, *always_edible, groups) {
                return Err(Reject::Invalid("饱腹已满"));
            }
        }
    }
    Ok(())
}

fn act_of(view: &dyn DietRead, intent: &Intent) -> Result<Act, Reject> {
    let creative = view.creative(intent.player);
    Ok(match &intent.op {
        Op::Elapse { dt_ms, .. } if creative || *dt_ms == 0 => Act::Noop,
        Op::Elapse { dt_ms, .. } => Act::Elapse(*dt_ms),
        Op::Exert(act) if creative || act.is_empty() => Act::Noop,
        Op::Exert(act) => Act::Exert(*act),
        Op::Advance { dt_ms, activity } if creative || (*dt_ms == 0 && activity.is_empty()) => {
            Act::Noop
        }
        Op::Advance { dt_ms, activity } => Act::Advance {
            dt_ms: *dt_ms,
            activity: *activity,
        },
        Op::Refill => Act::Refill,
        Op::Eat { .. } if creative => return Err(Reject::Invalid("创造模式不进食")),
        Op::Eat { food } => {
            let info = view.food(&food.item).ok_or(Reject::Invalid("不是食物"))?;
            let saturation = info.resolved_saturation();
            Act::Eat {
                key: food.item.clone(),
                satiety: info.satiety,
                saturation,
                always_edible: info.always_edible,
                groups: info.categories(),
            }
        }
    })
}

impl Domain for DietDomain {
    const ID: &'static str = DIET_ID;
    type Intent = Intent;
    type Plan = Plan;
    type View = dyn DietRead;
    type Stage = DietStage;

    fn check(view: &dyn DietRead, intent: &Intent) -> Result<Checked<Plan>, Reject> {
        let base = view.diet(intent.player).ok_or(Reject::Missing)?;
        let rev = view.rev(intent.player);
        if let Some(expected) = intent.expect_rev.filter(|&e| e != rev) {
            return Err(Reject::Stale {
                scope: scope(intent.player),
                expected,
                actual: rev,
            });
        }
        let act = act_of(view, intent)?;
        run(&mut base.clone(), &act)?;
        let pin = Pin {
            scope: scope(intent.player),
            rev,
        };
        let writes = if act == Act::Noop { vec![] } else { vec![pin] };
        Ok(Checked {
            plan: Plan {
                player: intent.player,
                act,
            },
            reads: vec![pin],
            writes,
            ledger: Ledger::default(),
        })
    }

    fn apply(view: &dyn DietRead, stage: &mut DietStage, plan: &Plan) -> Result<(), Reject> {
        if plan.act == Act::Noop {
            return Ok(());
        }
        let mut diet = match stage.writes.get(&plan.player) {
            Some(d) => d.clone(),
            None => view.diet(plan.player).ok_or(Reject::Missing)?.clone(),
        };
        run(&mut diet, &plan.act)?;
        stage.writes.insert(plan.player, diet);
        Ok(())
    }
}
