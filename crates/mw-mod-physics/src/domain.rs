//! `Domain` 实现：推进与通知两种意图，整个域一个修订作用域。

use crate::cells::{Cells, PhysicsRead, Pos};
use crate::{PhysicsStage, PhysicsState, PHYSICS_ID};
use mw_runtime::{Checked, Domain, Ledger, Pin, Reject, Scope};

/// 物理意图。`expect` 是请求里带的整域预期修订，`None` 表示不核对。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Intent {
    /// 推进到游戏毫秒 `until_ms`，补算上限见 [`PhysicsState::advance`]。
    Advance {
        /// 目标游戏毫秒，早于现时则不推进。
        until_ms: u64,
        /// 预期整域修订。
        expect: Option<u64>,
    },
    /// 这些位置的方块被改过，本格和邻格排入待查。
    Notify {
        /// 位置，不得为空。
        positions: Vec<Pos>,
        /// 预期整域修订。
        expect: Option<u64>,
    },
}

/// 域内计划：已核对的意图，纯数据。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PhysicsPlan {
    /// 已核对的意图。
    pub intent: Intent,
}

/// 域的视图：宿主的方块读取加物理状态。
pub trait PhysicsView: PhysicsRead {
    /// 当前提交的物理状态。
    fn state(&self) -> &PhysicsState;
}

/// 物理域。
pub struct PhysicsDomain;

fn scope() -> Scope {
    Scope::whole(PHYSICS_ID)
}

struct Reader<'a>(&'a dyn PhysicsView);

impl PhysicsRead for Reader<'_> {
    fn block(&self, pos: Pos) -> Option<mw_world::BlockId> {
        self.0.block(pos)
    }

    fn registry(&self) -> &dyn mw_world::BlockRegistry {
        self.0.registry()
    }
}

impl Domain for PhysicsDomain {
    const ID: &'static str = PHYSICS_ID;
    type Intent = Intent;
    type Plan = PhysicsPlan;
    type View = dyn PhysicsView;
    type Stage = PhysicsStage;

    fn check(view: &dyn PhysicsView, intent: &Intent) -> Result<Checked<PhysicsPlan>, Reject> {
        let (Intent::Advance { expect, .. } | Intent::Notify { expect, .. }) = intent;
        if matches!(intent, Intent::Notify { positions, .. } if positions.is_empty()) {
            return Err(Reject::Invalid("通知位置为空"));
        }
        let pin = Pin {
            scope: scope(),
            rev: view.state().rev(),
        };
        if let Some(expected) = expect.filter(|&e| e != pin.rev) {
            return Err(Reject::Stale {
                scope: pin.scope,
                expected,
                actual: pin.rev,
            });
        }
        Ok(Checked {
            plan: PhysicsPlan {
                intent: intent.clone(),
            },
            reads: vec![pin],
            writes: vec![pin],
            ledger: Ledger::default(),
        })
    }

    /// 在“视图加已暂存差量”上推进：状态取暂存的，否则取视图当前的；
    /// 格子读取叠上已暂存的写入，所以后一次调用看得到前一次的结果。
    fn apply(
        view: &dyn PhysicsView,
        stage: &mut PhysicsStage,
        plan: &PhysicsPlan,
    ) -> Result<(), Reject> {
        let mut state = stage.state.take().unwrap_or_else(|| view.state().clone());
        let reader = Reader(view);
        let mut cells = Cells::with_over(&reader, std::mem::take(&mut stage.sets));
        match &plan.intent {
            Intent::Advance { until_ms, .. } => {
                state.run(
                    &mut cells,
                    *until_ms,
                    &mut stage.broke,
                    &mut stage.decayed,
                    &mut stage.loose,
                );
            }
            Intent::Notify { positions, .. } => {
                let pos: Vec<_> = positions.iter().map(|p| crate::cells::bp(*p)).collect();
                state.observe(&cells, &pos);
            }
        }
        stage.sets = cells.into_sets().into_iter().collect();
        stage.state = Some(state);
        Ok(())
    }
}

/// 提交差量：把暂存状态换进去，修订加一。对已核对的修订不可失败；
/// 空差量不改修订。拟议的格子写入由宿主交给地形域，不在这里写。
pub fn commit(state: &mut PhysicsState, stage: PhysicsStage) {
    if let Some(next) = stage.state {
        let rev = state.rev.saturating_add(1);
        *state = next;
        state.rev = rev;
    }
}
