//! 领域契约：核对、叠加、提交与系统命令。

use super::*;
use crate::{
    commit, Intent, PhysicsDomain, PhysicsStage, PhysicsState, PhysicsSystem, PhysicsView,
    PHYSICS_ID,
};
use mw_runtime::action::Stage;
use mw_runtime::{Domain, Reject, Scope, System};

/// 拥有宿主与状态的视图，满足领域关联类型的 `'static` 要求。
struct View(Host, PhysicsState);

impl PhysicsRead for View {
    fn block(&self, pos: Pos) -> Option<BlockId> {
        self.0.block(pos)
    }

    fn registry(&self) -> &dyn BlockRegistry {
        self.0.registry()
    }
}

impl PhysicsView for View {
    fn state(&self) -> &PhysicsState {
        &self.1
    }
}

fn sand_world() -> View {
    let mut host = Host::new();
    host.put([1, 3, 1], host.sand);
    View(host, PhysicsState::new())
}

#[test]
fn notify_then_advance_stages_the_same_sets_as_direct_advance() {
    let view = sand_world();
    let host = &view.0;
    let mut stage = PhysicsStage::default();
    for intent in [
        Intent::Notify {
            positions: vec![[1, 3, 1]],
            expect: Some(0),
        },
        Intent::Advance {
            until_ms: 180,
            expect: Some(0),
        },
    ] {
        let checked = PhysicsDomain::check(&view, &intent).unwrap();
        assert!(checked.ledger.0.is_empty());
        let pin = checked.reads[0];
        assert_eq!(pin.scope, Scope::whole(PHYSICS_ID));
        assert_eq!(checked.writes, checked.reads);
        PhysicsDomain::apply(&view, &mut stage, &checked.plan).unwrap();
    }

    let mut direct = PhysicsState::new();
    direct.notify_changed(host, [1, 3, 1]);
    let proposed = direct.advance(host, 180);
    assert_eq!(stage.sets().collect::<Vec<_>>(), proposed.sets);
    assert_eq!(stage.state(), Some(&direct));
    assert!(!stage.is_empty());
    // 三个下落步，沙从 y=3 落到 y=0。
    assert!(proposed.sets.contains(&([1, 0, 1], host.sand)));

    let back = PhysicsStage::decode(&stage.encode()).unwrap();
    assert_eq!(back.state(), stage.state());
    assert_eq!(back.sets().collect::<Vec<_>>(), proposed.sets);
}

#[test]
fn check_rejects_stale_revision_and_empty_notify() {
    let mut view = sand_world();
    view.1.rev = 3;
    let stale = Intent::Advance {
        until_ms: 10,
        expect: Some(2),
    };
    assert!(matches!(
        PhysicsDomain::check(&view, &stale),
        Err(Reject::Stale {
            expected: 2,
            actual: 3,
            ..
        })
    ));
    let empty = Intent::Notify {
        positions: vec![],
        expect: None,
    };
    assert!(matches!(
        PhysicsDomain::check(&view, &empty),
        Err(Reject::Invalid(_))
    ));
}

#[test]
fn commit_swaps_state_and_bumps_revision() {
    let mut view = sand_world();
    let mut stage = PhysicsStage::default();
    {
        let plan = PhysicsDomain::check(
            &view,
            &Intent::Advance {
                until_ms: 600,
                expect: None,
            },
        )
        .unwrap()
        .plan;
        PhysicsDomain::apply(&view, &mut stage, &plan).unwrap();
    }
    let state = &mut view.1;
    commit(state, stage.clone());
    assert_eq!(state.rev(), 1);
    assert_eq!(state.now_ms(), 600);
    // 空差量不改修订。
    commit(state, PhysicsStage::default());
    assert_eq!(state.rev(), 1);
}

#[test]
fn system_command_applies_the_staged_state() {
    let view = sand_world();
    let mut stage = PhysicsStage::default();
    let plan = PhysicsDomain::check(
        &view,
        &Intent::Advance {
            until_ms: 120,
            expect: None,
        },
    )
    .unwrap()
    .plan;
    PhysicsDomain::apply(&view, &mut stage, &plan).unwrap();
    let mut sys = PhysicsSystem::new();
    let receipt = sys.command(120, &stage.encode()).unwrap();
    assert_eq!(receipt, 1u64.to_le_bytes());
    assert_eq!(sys.state().now_ms(), 120);
    assert!(sys.command(0, &[9]).is_err());
}
