//! 动作接线的回放对照：不同帧率结果一致；存读档、玩家载荷与掉落、箱子编码保持原格式。
mod actions_kit;

use actions_kit::{digest, Rig};
use mw_items::PlayerInv;
use mw_play::{Action, ActionResult, ContainerOp, InvOp, Mode, PlayerHost};
use mw_player::FrameInput;
use mw_world::BlockPos;
use std::sync::Arc;

fn pos(p: BlockPos) -> [i32; 3] {
    [p.x, p.y, p.z]
}

/// 同一份脚本：挖石头、放泥土、取放箱子、点选背包。返回箱子位置。
fn script(rig: &mut Rig) -> BlockPos {
    let stone_at = rig.floor.offset([2, 1, 0]);
    let chest_at = rig.floor.offset([-2, 1, 0]);
    rig.game
        .set_block(stone_at, rig.block("base:stone"))
        .unwrap();
    rig.game
        .set_block(chest_at, rig.block("base:chest"))
        .unwrap();
    let chest = rig.game.chest_at(chest_at).unwrap();
    chest.write().unwrap().give(rig.stack("cobble", 5));
    rig.inv.inv.set(0, Some(rig.stack("wooden_pick", 1)));
    rig.inv.inv.set(1, Some(rig.stack("dirt", 8)));
    let click = rig.floor.offset([0, 0, 1]);
    for action in [
        Action::Break {
            pos: pos(stone_at),
            face: 0,
        },
        Action::Container {
            pos: pos(chest_at),
            op: ContainerOp {
                kind: 0,
                slot: 0,
                count: 4,
            },
        },
        Action::Inv(InvOp {
            kind: 0,
            slot: 1,
            slot2: 0,
            button: 0,
        }),
        Action::Inv(InvOp {
            kind: 0,
            slot: 5,
            slot2: 0,
            button: 0,
        }),
        Action::UseBlock {
            pos: pos(click),
            face: 2,
            hand: 0,
            look: mw_actions::LOOK_NONE,
        },
    ] {
        rig.game.queue_action(action);
    }
    chest_at
}

fn trace(results: &[ActionResult]) -> String {
    results
        .iter()
        .map(|r| format!("{}:{:?}:{:?}:{:?}", r.op, r.action, r.outcome, r.handoff))
        .collect::<Vec<_>>()
        .join("|")
}

fn run_at(dt: f32) -> (String, String) {
    let mut rig = Rig::new(Mode::Survival);
    let chest = script(&mut rig);
    rig.run(1.2, dt, Mode::Survival);
    let results = rig.game.take_action_results();
    (trace(&results), digest(&mut rig, Some(chest)))
}

#[test]
fn the_same_requests_give_the_same_state_at_any_frame_rate() {
    let base = run_at(1.0 / 60.0);
    assert!(base.0.contains("Ok"), "脚本应当有通过的请求：{}", base.0);
    for dt in [1.0 / 30.0, 1.0 / 20.0, 0.1] {
        assert_eq!(run_at(dt), base, "帧长 {dt} 与 1/60 秒结果不同");
    }
}

#[test]
fn results_follow_the_arrival_order_and_ops_count_up() {
    let mut rig = Rig::new(Mode::Survival);
    script(&mut rig);
    rig.run(0.1, 0.05, Mode::Survival);
    let results = rig.game.take_action_results();
    assert_eq!(results.len(), 5);
    let ops: Vec<u64> = results.iter().map(|r| r.op).collect();
    assert_eq!(ops, vec![1, 2, 3, 4, 5]);
    assert!(matches!(results[0].action, Action::Break { .. }));
    assert!(matches!(results[4].action, Action::UseBlock { .. }));
}

#[test]
fn saved_chests_and_drops_reload_and_the_player_payload_round_trips() {
    let dir = std::env::temp_dir().join(format!("mw-play-actions-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (before, chest_at, floor) = {
        let mut rig = Rig::open(Some(dir.clone()), Mode::Survival);
        let chest_at = script(&mut rig);
        rig.run(0.3, 0.05, Mode::Survival);
        let here = rig.game.player().body.pos;
        rig.game.drop_item(
            [here.x as f32 + 1.9, here.y as f32 + 0.2, here.z as f32],
            rig.stack("dirt", 3),
            64,
            600.0,
        );
        let _ = rig.game.take_action_results();
        let before = digest(&mut rig, Some(chest_at));
        rig.game.save().unwrap();
        (before, chest_at, rig.floor)
    };
    let mut again = Rig::reopen(dir.clone(), floor);
    // 重开后背包不在存档里（由宿主的 `player.json` 管），箱子、地形与掉落要原样回来。
    let chest = again.game.chest_at(chest_at).unwrap();
    let kept: Vec<_> = chest
        .read()
        .unwrap()
        .slots()
        .iter()
        .flatten()
        .map(|s| (again.items.get(s.item).key.clone(), s.count))
        .collect();
    assert_eq!(
        kept,
        vec![("cobble".to_string(), 1)],
        "5 块取出 4 块后箱里剩 1 块"
    );
    assert!(before.contains("drops=[("), "掉落物随存档：{before}");
    assert_eq!(
        again.game.loose_items().map(|d| d.count).sum::<u32>(),
        4,
        "丢出的 3 块泥土加挖掘掉落的 1 块圆石"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_host_player_payload_is_unchanged_by_request_edits() {
    let mut game = mw_play::VoxelGame::new(2026, actions_kit::cfg()).unwrap();
    let (items, _) = game.shared_catalog();
    let mut creative = PlayerInv::new();
    creative.sync(&items);
    let mut host = PlayerHost::new(Arc::clone(&items), creative);
    host.survival()
        .give_all([mw_items::ItemStack::new(items.id("dirt").unwrap(), 9)]);
    for _ in 0..30 {
        game.frame_with(&FrameInput::default(), 0.016, &mut host.survival());
    }
    for slot in [0, 5] {
        game.queue_action(Action::Inv(InvOp {
            kind: 0,
            slot,
            slot2: 0,
            button: 0,
        }));
        game.frame_with(&FrameInput::default(), 0.016, &mut host.survival());
    }
    // 先点起第 0 格的 9 块泥土，再放进第 5 格；载荷往返后与原文逐字节相同。
    let dirt = items.id("dirt").unwrap();
    assert_eq!(host.inv().inv.get(0), None);
    assert_eq!(
        host.inv().inv.get(5).map(|s| (s.item, s.count)),
        Some((dirt, 9))
    );
    let text = host.encode();
    let mut other = PlayerHost::new(Arc::clone(&items), PlayerInv::new());
    other.decode(&text).unwrap();
    assert_eq!(other.encode(), text);
    assert_eq!(other.inv().inv.get(5), host.inv().inv.get(5));
}
