//! 放置前置条件：被挡下时原因原样返回、状态不变；创造模式放行。
mod basekit;

use basekit::terrain::{DIRT, STONE};
use basekit::*;
use mw_actions::base::{run_base, BaseViews};
use mw_actions::Action;
use mw_runtime::action::{PlaceGate, Reject};

struct NoDirt;
impl PlaceGate for NoDirt {
    fn blocked(&self, _: u64, item: &str) -> Option<&'static str> {
        item.ends_with("dirt").then_some("需要先完成研究：测试")
    }
}

fn place() -> Action {
    Action::UseBlock {
        pos: AHEAD,
        face: 5,
        hand: 0,
        look: mw_actions::LOOK_NONE,
    }
}

#[test]
fn gate_rejects_with_reason_and_changes_nothing() {
    let mut w = World::new();
    w.join(ME, &[("dirt", 3)]);
    w.put_block(AHEAD, STONE);
    let req = w.request(ME, place());
    let before = w.digest();
    let views = BaseViews {
        gate: &NoDirt,
        ..w.views()
    };
    assert_eq!(
        run_base(&views, &req).map(|_| ()).unwrap_err(),
        Reject::Invalid("需要先完成研究：测试")
    );
    assert_eq!(w.digest(), before);
    // 同一请求没有前置条件时放得下。
    w.exec(&req).unwrap();
    assert_eq!(w.terrain.blocks.get(&[0, 65, 1]), Some(&DIRT));
}
