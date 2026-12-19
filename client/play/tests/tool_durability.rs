//! 生存模式挖掘损耗耐久、破损提示、存档往返与创造模式不损耗的端到端测试。

use glam::Vec2;
use mw_items::{Inventory, ItemStack, PlayerInv};
use mw_play::{default_items, Mode, Survival, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, AIR};

fn cfg() -> StreamConfig {
    StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    }
}

fn settle(game: &mut VoxelGame, s: &mut Survival) {
    for _ in 0..300 {
        game.frame_with(&FrameInput::default(), 0.016, s);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

fn look_down(game: &mut VoxelGame, s: &mut Survival) -> BlockPos {
    let look = FrameInput {
        mouse_delta: Vec2::new(0., 4000.),
        ..FrameInput::default()
    };
    let cell = game
        .frame_with(&look, 0.016, s)
        .target
        .expect("脚下应有目标方块")
        .cell;
    BlockPos::new(cell.x, cell.y, cell.z)
}

fn break_block(
    game: &mut VoxelGame,
    s: &mut Survival,
    at: BlockPos,
    block_name: &str,
) -> Vec<String> {
    let block = game.registry().lookup(block_name).unwrap();
    game.set_block(at, block);
    let stand = glam::Vec3::new(at.x as f32 + 0.5, at.y as f32 + 1.0, at.z as f32 + 0.5);
    game.player_mut().teleport(stand);
    game.frame_with(&FrameInput::default(), 0.5, s);
    let attack = FrameInput {
        attack_held: true,
        ..FrameInput::default()
    };
    let mut notices = Vec::new();
    for _ in 0..2000 {
        let out = game.frame_with(&attack, 0.01, s);
        notices.extend(out.notices);
        if game.block(at) == Some(AIR) {
            return notices;
        }
    }
    panic!("未能挖开 {block_name}");
}

#[test]
fn survival_deducts_durability_breaks_tool_with_notice_and_saves_wear() {
    let (items, _) = default_items().unwrap();
    let pick_id = items.id("wooden_pick").unwrap();
    let max_dur = items.get(pick_id).tool.unwrap().max_durability;

    let mut game = VoxelGame::open(None, 2026, cfg()).unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    inv.inv.set(0, Some(ItemStack::new(pick_id, 1)));
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    settle(&mut game, &mut s);
    let at = look_down(&mut game, &mut s);

    // 挖开 1 格方块，耐久减 1。
    let notices = break_block(&mut game, &mut s, at, "base:stone");
    assert!(notices.is_empty(), "未破损时不应发破损提示: {notices:?}");
    let after_one = s.inv.inv.get(0).unwrap();
    assert_eq!(
        items.tool_durability(after_one),
        Some((max_dur - 1, max_dur))
    );

    // 玩家存档与读档保留精确损耗。
    let saved = mw_items::save::player_to_json(&items, s.inv);
    let reloaded = mw_items::save::player_from_json(&items, &saved).unwrap();
    assert_eq!(
        items.tool_durability(reloaded.inv.get(0).unwrap()),
        Some((max_dur - 1, max_dur))
    );

    // 磨损工具不与全新工具合并。
    let fresh = ItemStack::new(pick_id, 1);
    assert!(!after_one.same_kind(&fresh));
    let mut bag = Inventory::new(2);
    assert!(bag.insert(&items, fresh).is_none());
    assert!(bag.insert(&items, after_one).is_none());
    assert_eq!(bag.get(0), Some(fresh));
    assert_eq!(bag.get(1), Some(after_one));

    // 将耐久耗至仅剩 1 点，再挖开 1 格后工具消失并发出破损提示。
    let last_point = items.damage_tool(fresh, max_dur - 1).unwrap();
    assert_eq!(items.tool_durability(last_point), Some((1, max_dur)));
    s.inv.inv.set(0, Some(last_point));
    let notices = break_block(&mut game, &mut s, at, "base:stone");
    assert_eq!(s.inv.inv.get(0), None, "耐久耗尽后工具应移除");
    let expected = format!("{} 已损坏", items.get(pick_id).name);
    assert!(
        notices.iter().any(|n| n == &expected),
        "预期包含破损提示 {expected:?}，实际 {notices:?}"
    );
}

#[test]
fn creative_mode_does_not_deduct_tool_durability() {
    let (items, _) = default_items().unwrap();
    let pick_id = items.id("wooden_pick").unwrap();
    let max_dur = items.get(pick_id).tool.unwrap().max_durability;

    let mut game = VoxelGame::open(None, 2026, cfg()).unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    inv.inv.set(0, Some(ItemStack::new(pick_id, 1)));
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Creative,
    };
    settle(&mut game, &mut s);
    let at = look_down(&mut game, &mut s);

    let notices = break_block(&mut game, &mut s, at, "base:stone");
    assert!(notices.is_empty());
    let held = s.inv.inv.get(0).unwrap();
    assert_eq!(items.tool_durability(held), Some((max_dur, max_dur)));
    assert_eq!(held.data, None);
}
