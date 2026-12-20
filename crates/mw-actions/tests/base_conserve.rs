//! 守恒：一串操作之后，期初 + 铸造 - 销毁 = 背包 + 容器 + 地面。
mod basekit;

use basekit::terrain::{CHEST, STONE};
use basekit::*;
use mw_actions::{spec, Action, ContainerOp, InvOp};
use mw_mod_drops::DropsRead;

const ITEMS: [&str; 6] = ["cobble", "dirt", "stone", "chest", "pick_stone", "axe"];

fn select(slot: u16) -> Action {
    Action::Inv(InvOp {
        kind: 3,
        slot,
        slot2: 0,
        button: 0,
    })
}

#[test]
fn every_step_balances_against_world_totals() {
    let mut w = World::new();
    w.join(ME, &[("pick_stone", 1), ("dirt", 2)]);
    w.join(OTHER, &[]);
    w.put_block(AHEAD, CHEST);
    w.put_chest(AHEAD, &[("cobble", 7), ("dirt", 3)]);
    w.put_block([0, 65, 3], STONE);
    let pile = w.put_drop([0.5, 64.5, 1.5], "stone", 20);
    let mut expected: Vec<i64> = ITEMS.iter().map(|i| w.total(i)).collect();

    let steps = [
        (
            ME,
            Action::Container {
                pos: AHEAD,
                op: ContainerOp {
                    kind: 0,
                    slot: 0,
                    count: 4,
                },
            },
        ),
        (ME, Action::Pickup { drop_id: pile }),
        (OTHER, Action::Pickup { drop_id: pile }),
        (
            ME,
            Action::Break {
                pos: AHEAD,
                face: 5,
            },
        ),
        (ME, select(1)),
        (
            ME,
            Action::UseBlock {
                pos: [0, 65, 3],
                face: 5,
                hand: 0,
                look: mw_actions::LOOK_NONE,
            },
        ),
        (
            ME,
            Action::Break {
                pos: AHEAD,
                face: 5,
            },
        ),
        (ME, select(0)),
        (
            ME,
            Action::Break {
                pos: [0, 65, 3],
                face: 5,
            },
        ),
    ];
    let mut done = 0;
    for (who, action) in steps {
        let kind = action.kind();
        let req = w.request(who, action);
        let Ok(out) = w.exec(&req) else { continue };
        done += 1;
        assert!(out.ledger.check_conservation(spec(kind).allowed).is_ok());
        for (i, item) in ITEMS.iter().enumerate() {
            expected[i] += net_minted(&out.ledger, item);
            assert_eq!(w.total(item), expected[i], "{kind:?} 之后 {item}");
        }
    }
    // 第三步被拒（堆已被取走），其余都应成功。
    assert_eq!(done, 8);
    assert!(w.drops.get(pile).is_none());
}
