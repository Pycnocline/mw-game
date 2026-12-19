use glam::Vec2;
use mw_items::{ItemStack, PlayerInv};
use mw_play::default_items;
use mw_play::{Mode, Survival, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;

fn cfg() -> StreamConfig {
    StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    }
}

fn total(p: &PlayerInv) -> u32 {
    p.inv.slots().iter().flatten().map(|s| s.count).sum()
}

/// 站稳后低头看脚下，连续按住攻击 `secs` 秒，返回本帧提示。
fn dig(game: &mut VoxelGame, s: &mut Survival, secs: f32) -> Vec<String> {
    let look = FrameInput {
        mouse_delta: Vec2::new(0., 4000.),
        ..FrameInput::default()
    };
    game.frame_with(&look, 0.016, s);
    let attack = FrameInput {
        attack_held: true,
        ..FrameInput::default()
    };
    let mut notices = Vec::new();
    for _ in 0..(secs / 0.05) as usize {
        notices.extend(game.frame_with(&attack, 0.05, s).notices);
    }
    notices
}

fn settle(game: &mut VoxelGame, s: &mut Survival) {
    for _ in 0..300 {
        game.frame_with(&FrameInput::default(), 0.016, s);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

#[test]
fn digging_fills_the_backpack_and_placing_uses_it_up() {
    let (items, _) = default_items().unwrap();
    let mut game = VoxelGame::open(None, 2026, cfg()).unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    settle(&mut game, &mut s);
    assert_eq!(total(s.inv), 0);
    dig(&mut game, &mut s, 3.0);
    assert!(total(s.inv) >= 1, "挖到的方块进了背包");
}

#[test]
fn placing_consumes_the_held_item_only_in_survival() {
    let (items, _) = default_items().unwrap();
    let game = VoxelGame::open(None, 2026, cfg()).unwrap();
    let dirt = items.id("dirt").unwrap();
    let block = game.bindings().block_of(dirt).expect("泥土能放置");
    assert_eq!(game.bindings().item_of(block), Some(dirt));
    assert_eq!(
        game.bindings().block_of(items.id("iron_pick").unwrap()),
        None
    );
    for (mode, left) in [(Mode::Survival, 1), (Mode::Creative, 2)] {
        let mut inv = PlayerInv::new();
        inv.sync(&items);
        inv.inv.set(0, Some(ItemStack::new(dirt, 2)));
        let mut s = Survival {
            inv: &mut inv,
            items: &items,
            mode,
        };
        assert_eq!(s.held_block(game.bindings()), Some(block));
        s.consume_placed();
        assert_eq!(total(s.inv), left);
    }
}

#[test]
fn creative_digs_for_nothing_and_places_for_free() {
    let (items, _) = default_items().unwrap();
    let mut game = VoxelGame::open(None, 2026, cfg()).unwrap();
    let mut inv = game.bindings().creative_kit(&items, game.registry());
    assert_eq!(total(&inv), 0, "创造背包一开始是空的");
    inv.inv
        .set(0, Some(ItemStack::new(items.id("stone").unwrap(), 64)));
    let before = total(&inv);
    assert!(before > 0);
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Creative,
    };
    settle(&mut game, &mut s);
    dig(&mut game, &mut s, 3.0);
    let place = FrameInput {
        use_pressed: true,
        ..FrameInput::default()
    };
    game.frame_with(&place, 0.016, &mut s);
    assert_eq!(total(s.inv), before);
}

#[test]
fn the_offhand_places_when_the_main_hand_has_nothing_to_place() {
    let (items, _) = default_items().unwrap();
    let game = VoxelGame::open(None, 2026, cfg()).unwrap();
    let dirt = items.id("dirt").unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    inv.inv
        .set(0, Some(ItemStack::new(items.id("iron_pick").unwrap(), 1)));
    inv.off.set(0, Some(ItemStack::new(dirt, 2)));
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let (_, hand) = s.placing(game.bindings()).expect("镐不能放，用副手的泥土");
    assert_eq!(hand, mw_play::Hand::Off);
    s.consume_from(hand);
    assert_eq!(s.inv.off_held().map(|x| x.count), Some(1));
    // 主手能放时用主手。
    s.inv.inv.set(0, Some(ItemStack::new(dirt, 1)));
    assert_eq!(s.placing(game.bindings()).unwrap().1, mw_play::Hand::Main);
}

#[test]
fn creative_breaks_instantly_without_drops_and_a_sword_does_not_break() {
    let (items, _) = default_items().unwrap();
    let mut game = VoxelGame::open(None, 2026, cfg()).unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Creative,
    };
    settle(&mut game, &mut s);
    let look = FrameInput {
        mouse_delta: Vec2::new(0., 4000.),
        ..FrameInput::default()
    };
    let cell = game
        .frame_with(&look, 0.016, &mut s)
        .target
        .expect("看着脚下")
        .cell;
    let at = mw_world::BlockPos::new(cell.x, cell.y, cell.z);
    let before = game.block(at).expect("已加载");
    let attack = FrameInput {
        attack_held: true,
        ..FrameInput::default()
    };
    game.frame_with(&attack, 0.016, &mut s);
    assert_eq!(
        game.block(at),
        Some(mw_world::AIR),
        "创造模式一帧就破（原先是 {before:?}）"
    );
    assert_eq!(total(s.inv), 0, "创造模式破坏不掉落");
    assert!(mw_play::is_weapon("iron_sword") && !mw_play::is_weapon("iron_ingot"));
}

#[test]
fn stone_drops_cobble_while_keeping_stone_item_identity() {
    let (items, _) = default_items().unwrap();
    let game = VoxelGame::open(None, 2026, cfg()).unwrap();
    let stone_block = mw_world::BlockRegistry::lookup(game.registry(), "base:stone").unwrap();
    let stone_item = items.id("stone").unwrap();
    let cobble_item = items.id("cobble").unwrap();
    assert_eq!(game.bindings().item_of(stone_block), Some(stone_item));
    assert_eq!(game.bindings().drop_of(stone_block), Some(cobble_item));

    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    assert!(s.can_break(game.bindings(), stone_block).is_ok());
    s.collect_break(game.bindings(), stone_block);
    assert_eq!(s.inv.inv.count(cobble_item), 1, "挖石头得到圆石");
    assert_eq!(s.inv.inv.count(stone_item), 0, "挖石头不直接得原石");

    // 背包里塞满原石且空位占满：因为掉落是圆石，can_break 必须判定为放不下。
    for slot in 0..s.inv.inv.len() {
        s.inv.inv.set(slot, Some(ItemStack::new(stone_item, 1)));
    }
    assert!(s.can_break(game.bindings(), stone_block).is_err());
}

#[test]
fn main_hand_right_click_items_block_offhand_placement() {
    let (items, _) = default_items().unwrap();
    let game = VoxelGame::open(None, 2026, cfg()).unwrap();
    let dirt = items.id("dirt").unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    inv.off.set(0, Some(ItemStack::new(dirt, 2)));
    for key in [
        "bucket",
        "bucket_water",
        "bucket_lava",
        #[cfg(feature = "factory")]
        "flow_tool",
        #[cfg(feature = "factory")]
        "labeler",
        "berry",
    ] {
        let id = items.id(key).unwrap();
        inv.inv.set(0, Some(ItemStack::new(id, 1)));
        let s = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Survival,
        };
        assert_eq!(
            s.placing(game.bindings()),
            None,
            "主手拿 {key} 时不应退回副手放置"
        );
    }
}
