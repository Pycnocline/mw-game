//! 单机动作经 `mw-actions` 编排后的行为：期望值由规则手算，不取自被测实现的输出。
mod actions_kit;

use actions_kit::Rig;
use mw_play::{Action, ContainerOp, InvOp, Mode, Reject};
use mw_world::{BlockPos, AIR};

const FACE_POS_X: u8 = 0;

fn pos(p: BlockPos) -> [i32; 3] {
    [p.x, p.y, p.z]
}

#[test]
fn breaking_stone_gives_cobble_wears_the_pick_and_removes_the_block() {
    let mut rig = Rig::new(Mode::Survival);
    let pick = rig.stack("wooden_pick", 1);
    rig.inv.inv.set(0, Some(pick));
    let at = rig.floor.offset([2, 1, 0]);
    let stone = rig.block("base:stone");
    rig.game.set_block(at, stone).unwrap();
    let res = rig.act(
        Action::Break {
            pos: pos(at),
            face: FACE_POS_X,
        },
        Mode::Survival,
    );
    assert!(res.outcome.is_ok(), "{:?}", res.outcome);
    assert_eq!(rig.game.block(at), Some(AIR));
    // 石头掉落的是圆石，一块，先落在方块位置（400 ms 延迟）；木镐磨损一点，结果等于旧路径用的 `damage_tool(.., 1)`。
    assert_eq!(rig.count("cobble"), 0, "生存挖掘不直接进背包");
    assert_eq!(rig.count("stone"), 0);
    let worn = rig.items.damage_tool(pick, 1).unwrap();
    assert_eq!(rig.inv.inv.get(0), Some(worn));
    let drops: Vec<_> = rig.game.loose_items().collect();
    assert_eq!(drops.len(), 1, "掉落在原方块位置");
    assert_eq!(drops[0].item, rig.id("cobble").0);
    assert_eq!(drops[0].count, 1);
    assert_eq!(
        (drops[0].pos[0], drops[0].pos[2]),
        (at.x as f32 + 0.5, at.z as f32 + 0.5)
    );
    assert!((drops[0].pos[1] - (at.y as f32 + 0.5)).abs() < 0.15);
    assert!(drops[0].delay > 0.35 && drops[0].delay <= 0.4 + 1e-4);
}

/// 行为变更（#2658）：徒手挖石头不再整次拒绝，而是破坏方块且零掉落。
#[test]
fn the_request_path_breaks_a_stone_without_a_pick_with_no_drops() {
    let mut rig = Rig::new(Mode::Survival);
    let at = rig.floor.offset([2, 1, 0]);
    rig.game.set_block(at, rig.block("base:stone")).unwrap();
    let res = rig.act(
        Action::Break {
            pos: pos(at),
            face: 0,
        },
        Mode::Survival,
    );
    assert!(res.outcome.is_ok(), "{:?}", res.outcome);
    assert_eq!(rig.game.block(at), Some(AIR));
    assert_eq!(rig.count("cobble"), 0);
    assert_eq!(rig.game.loose_items().count(), 0);
}

#[test]
fn placing_consumes_exactly_one_held_block() {
    let mut rig = Rig::new(Mode::Survival);
    rig.inv.inv.set(0, Some(rig.stack("dirt", 10)));
    let click = rig.floor.offset([1, 0, 0]);
    let target = click.offset([0, 1, 0]);
    let res = rig.act(
        Action::UseBlock {
            pos: pos(click),
            face: 2,
            hand: 0,
            look: mw_actions::LOOK_NONE,
        },
        Mode::Survival,
    );
    assert!(res.outcome.is_ok(), "{:?}", res.outcome);
    assert_eq!(rig.game.block(target), Some(rig.block("base:dirt")));
    assert_eq!(rig.count("dirt"), 9);
    // 同一格已被占用，再放一次被拒绝，数量不变。
    let again = rig.act(
        Action::UseBlock {
            pos: pos(click),
            face: 2,
            hand: 0,
            look: mw_actions::LOOK_NONE,
        },
        Mode::Survival,
    );
    assert!(again.outcome.is_err());
    assert_eq!(rig.count("dirt"), 9);
}

#[test]
fn a_drop_is_picked_up_once_even_when_requested_twice() {
    let mut rig = Rig::new(Mode::Survival);
    let here = rig.game.player().body.pos;
    // 在触达（2.5 米）内、吸附（1.8 米）外，不会被自动拾取；冷却 1 秒。撒落会让它再滑开约半米。
    rig.game.drop_item(
        [here.x as f32 + 1.9, here.y as f32 + 0.2, here.z as f32],
        rig.stack("dirt", 4),
        64,
        1.0,
    );
    let id = rig.game.loose_items().next().expect("掉落已生成").id;
    // 冷却中：被拒绝，什么都不变。
    let early = rig.act(Action::Pickup { drop_id: id }, Mode::Survival);
    assert!(early.outcome.is_err(), "{:?}", early.outcome);
    assert_eq!(rig.count("dirt"), 0);
    rig.run(1.1, 0.05, Mode::Survival);
    assert_eq!(
        rig.count("dirt"),
        0,
        "冷却过了但没有请求，也没进入自动拾取半径"
    );
    rig.game.queue_action(Action::Pickup { drop_id: id });
    rig.game.queue_action(Action::Pickup { drop_id: id });
    rig.run(0.05, 0.05, Mode::Survival);
    let results = rig.game.take_action_results();
    // 两条请求同刻到达，先到者入账，后到者读到堆已不在。
    assert!(results[0].outcome.is_ok(), "{:?}", results[0].outcome);
    assert_eq!(results[1].outcome, Err(Reject::Missing));
    assert_eq!(rig.count("dirt"), 4, "同一堆只入账一次");
    assert_eq!(rig.game.loose_items().count(), 0);
}

#[test]
fn chest_transfers_conserve_items_and_hand_off() {
    let mut rig = Rig::new(Mode::Survival);
    let chest_at = rig.floor.offset([2, 1, 0]);
    rig.game
        .set_block(chest_at, rig.block("base:chest"))
        .unwrap();
    let shared = rig.game.chest_at(chest_at).unwrap();
    shared.write().unwrap().give(rig.stack("cobble", 5));
    rig.inv.inv.set(0, Some(rig.stack("dirt", 7)));
    let total = |rig: &Rig, key: &str| {
        let id = rig.id(key);
        rig.count(key) + shared.read().unwrap().count_of(id.0)
    };
    let (c0, d0) = (total(&rig, "cobble"), total(&rig, "dirt"));
    let op = |kind, slot, count| Action::Container {
        pos: pos(chest_at),
        op: ContainerOp { kind, slot, count },
    };
    // 取出 3 块圆石：背包 3，箱内 2。
    let r = rig.act(op(0, 0, 3), Mode::Survival);
    assert!(r.outcome.is_ok(), "{:?}", r.outcome);
    assert_eq!(r.handoff, Some(mw_play::HandoffKind::ContainerTransfer));
    assert_eq!(rig.count("cobble"), 3);
    assert_eq!(shared.read().unwrap().count_of(rig.id("cobble").0), 2);
    // 放入手持的 2 块泥土：背包 5，箱内 2。
    let r = rig.act(op(1, 1, 2), Mode::Survival);
    assert!(r.outcome.is_ok(), "{:?}", r.outcome);
    assert_eq!(rig.count("dirt"), 5);
    assert_eq!(shared.read().unwrap().count_of(rig.id("dirt").0), 2);
    // 取出超过箱内数量被整条拒绝，什么都不变。
    assert!(rig.act(op(0, 0, 9), Mode::Survival).outcome.is_err());
    assert_eq!((total(&rig, "cobble"), total(&rig, "dirt")), (c0, d0));
}

#[test]
fn inventory_click_moves_a_stack_to_the_cursor_and_back() {
    let mut rig = Rig::new(Mode::Survival);
    rig.inv.inv.set(3, Some(rig.stack("dirt", 6)));
    let click = |slot| {
        Action::Inv(InvOp {
            kind: 0,
            slot,
            slot2: 0,
            button: 0,
        })
    };
    assert!(rig.act(click(3), Mode::Survival).outcome.is_ok());
    assert_eq!(rig.inv.inv.get(3), None);
    assert_eq!(rig.inv.cursor.0, Some(rig.stack("dirt", 6)));
    assert!(rig.act(click(4), Mode::Survival).outcome.is_ok());
    assert_eq!(rig.inv.inv.get(4), Some(rig.stack("dirt", 6)));
    assert_eq!(rig.inv.cursor.0, None);
}

#[test]
fn breaking_a_chest_moves_its_content_into_the_pack_in_one_step() {
    let mut rig = Rig::new(Mode::Survival);
    let at = rig.floor.offset([2, 1, 0]);
    rig.game.set_block(at, rig.block("base:chest")).unwrap();
    let shared = rig.game.chest_at(at).unwrap();
    shared.write().unwrap().give(rig.stack("cobble", 5));
    let res = rig.act(
        Action::Break {
            pos: pos(at),
            face: 0,
        },
        Mode::Survival,
    );
    assert!(res.outcome.is_ok(), "{:?}", res.outcome);
    assert_eq!(res.handoff, Some(mw_play::HandoffKind::BreakContainer));
    assert_eq!(rig.game.block(at), Some(AIR));
    assert_eq!(rig.count("cobble"), 5);
    assert_eq!(rig.count("chest"), 0, "箱子自身掉落落地");
    rig.run(0.2, 0.016, Mode::Survival);
    let drops: Vec<_> = rig.game.loose_items().collect();
    assert_eq!(
        drops.len(),
        1,
        "只有箱子自身掉在地上，箱内物品没有再落到地上"
    );
    assert_eq!(drops[0].item, rig.id("chest").0);
    assert_eq!(drops[0].count, 1);
}

#[test]
fn creative_break_takes_the_block_without_drops_or_wear() {
    let mut rig = Rig::new(Mode::Creative);
    let pick = rig.stack("wooden_pick", 1);
    rig.inv.inv.set(0, Some(pick));
    let at = rig.floor.offset([2, 1, 0]);
    rig.game.set_block(at, rig.block("base:stone")).unwrap();
    let res = rig.act(
        Action::Break {
            pos: pos(at),
            face: FACE_POS_X,
        },
        Mode::Creative,
    );
    assert!(res.outcome.is_ok(), "{:?}", res.outcome);
    assert_eq!(rig.game.block(at), Some(AIR));
    assert_eq!(rig.count("cobble"), 0, "创造模式不掉落");
    assert_eq!(rig.inv.inv.get(0), Some(pick), "镐不磨损");
    assert_eq!(rig.game.loose_items().count(), 0);
}

#[test]
fn creative_placing_keeps_the_stack() {
    let mut rig = Rig::new(Mode::Creative);
    rig.inv.inv.set(0, Some(rig.stack("dirt", 3)));
    let click = rig.floor.offset([1, 0, 0]);
    let res = rig.act(
        Action::UseBlock {
            pos: pos(click),
            face: 2,
            hand: 0,
            look: mw_actions::LOOK_NONE,
        },
        Mode::Creative,
    );
    assert!(res.outcome.is_ok(), "{:?}", res.outcome);
    assert_eq!(
        rig.game.block(click.offset([0, 1, 0])),
        Some(rig.block("base:dirt"))
    );
    assert_eq!(rig.count("dirt"), 3);
}

#[test]
fn off_hand_placing_consumes_only_the_off_hand() {
    let mut rig = Rig::new(Mode::Survival);
    rig.inv.inv.set(0, Some(rig.stack("stone", 5)));
    rig.inv.off.set(0, Some(rig.stack("dirt", 4)));
    let click = rig.floor.offset([1, 0, 0]);
    let res = rig.act(
        Action::UseBlock {
            pos: pos(click),
            face: 2,
            hand: 1,
            look: mw_actions::LOOK_NONE,
        },
        Mode::Survival,
    );
    assert!(res.outcome.is_ok(), "{:?}", res.outcome);
    assert_eq!(
        rig.game.block(click.offset([0, 1, 0])),
        Some(rig.block("base:dirt"))
    );
    assert_eq!(rig.inv.off.get(0).map(|s| s.count), Some(3));
    assert_eq!(rig.inv.inv.get(0).map(|s| s.count), Some(5));
}
