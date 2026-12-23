//! 熔炉经 `mw-actions` 的放入、取出与拆除：期望值按规则手算。
mod actions_kit;

use actions_kit::Rig;
use mw_play::{Action, ContainerOp, HandoffKind, Mode, Reject};
use mw_world::{BlockPos, AIR};

fn pos(p: BlockPos) -> [i32; 3] {
    [p.x, p.y, p.z]
}

fn furnace(rig: &mut Rig) -> (BlockPos, mw_play::SharedFurnace) {
    let at = rig.floor.offset([2, 1, 0]);
    rig.game.set_block(at, rig.block("base:furnace")).unwrap();
    let shared = rig.game.furnace_at(at).unwrap();
    (at, shared)
}

fn op(at: BlockPos, kind: u8, slot: u16, count: u32) -> Action {
    Action::Container {
        pos: pos(at),
        op: ContainerOp { kind, slot, count },
    }
}

#[test]
fn putting_fuel_and_taking_output_go_through_actions_and_keep_the_burn_state() {
    let mut rig = Rig::new(Mode::Survival);
    let (at, shared) = furnace(&mut rig);
    {
        let mut f = shared.write().unwrap();
        f.fuel_left_ms = 5_000;
        f.fuel_max_ms = 32_000;
        f.output = Some(rig.stack("cobble", 4));
    }
    rig.inv.inv.set(0, Some(rig.stack("coal", 6)));
    let r = rig.act(op(at, 1, 2, 2), Mode::Survival);
    assert!(r.outcome.is_ok(), "{:?}", r.outcome);
    assert_eq!(r.handoff, Some(HandoffKind::ContainerTransfer));
    assert_eq!(rig.count("coal"), 4);
    assert_eq!(shared.read().unwrap().fuel, Some(rig.stack("coal", 2)));
    // 取出输出槽的 3 块：背包 3，炉内剩 1。
    assert!(rig.act(op(at, 0, 3, 3), Mode::Survival).outcome.is_ok());
    assert_eq!(rig.count("cobble"), 3);
    let f = shared.read().unwrap();
    assert_eq!(f.output, Some(rig.stack("cobble", 1)));
    // 燃烧状态没被转移覆盖：初始时长不变，剩余时间只随模拟步减少（精确保留见域测试）。
    assert_eq!(f.fuel_max_ms, 32_000);
    assert!(
        (4_000..=5_000).contains(&f.fuel_left_ms),
        "{}",
        f.fuel_left_ms
    );
}

#[test]
fn the_fuel_and_output_slots_refuse_wrong_items_and_change_nothing() {
    let mut rig = Rig::new(Mode::Survival);
    let (at, shared) = furnace(&mut rig);
    rig.inv.inv.set(0, Some(rig.stack("dirt", 5)));
    for slot in [2, 3] {
        let r = rig.act(op(at, 1, slot, 1), Mode::Survival);
        assert!(matches!(r.outcome, Err(Reject::Invalid(_))), "{slot}");
    }
    assert_eq!(rig.count("dirt"), 5);
    assert_eq!(shared.read().unwrap().fuel, None);
    assert_eq!(shared.read().unwrap().output, None);
    // 输入槽什么都收。
    assert!(rig.act(op(at, 1, 0, 5), Mode::Survival).outcome.is_ok());
    assert_eq!(rig.count("dirt"), 0);
    assert_eq!(shared.read().unwrap().inputs[0], Some(rig.stack("dirt", 5)));
}

#[test]
fn breaking_a_furnace_moves_all_four_slots_into_the_pack_in_one_step() {
    let mut rig = Rig::new(Mode::Survival);
    let (at, shared) = furnace(&mut rig);
    {
        let mut f = shared.write().unwrap();
        f.inputs[0] = Some(rig.stack("dirt", 3));
        f.inputs[1] = Some(rig.stack("cobble", 2));
        f.fuel = Some(rig.stack("coal", 7));
        f.output = Some(rig.stack("stone", 1));
    }
    let res = rig.act(
        Action::Break {
            pos: pos(at),
            face: 0,
        },
        Mode::Survival,
    );
    assert!(res.outcome.is_ok(), "{:?}", res.outcome);
    assert_eq!(res.handoff, Some(HandoffKind::BreakContainer));
    assert_eq!(rig.game.block(at), Some(AIR));
    for (key, n) in [("dirt", 3), ("cobble", 2), ("coal", 7), ("stone", 1)] {
        assert_eq!(rig.count(key), n, "{key}");
    }
    rig.run(0.2, 0.016, Mode::Survival);
    let drops: Vec<_> = rig.game.loose_items().collect();
    assert_eq!(drops.len(), 1, "只有熔炉自身掉在地上，炉内物品已直转背包");
    assert_eq!(drops[0].item, rig.id("furnace").0);
    assert_eq!(drops[0].count, 1);
}
