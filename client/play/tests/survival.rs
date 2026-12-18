use glam::Vec2;
use mw_items::{builtin, ItemStack, PlayerInv};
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
    let (items, _) = builtin().unwrap();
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
    let (items, _) = builtin().unwrap();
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
fn a_full_backpack_refuses_to_dig() {
    let (items, _) = builtin().unwrap();
    let mut game = VoxelGame::open(None, 2026, cfg()).unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let pick = items.id("iron_pick").unwrap();
    for i in 0..inv.inv.len() {
        inv.inv.set(i, Some(ItemStack::new(pick, 1)));
    }
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    settle(&mut game, &mut s);
    let notices = dig(&mut game, &mut s, 3.0);
    assert!(notices.iter().any(|n| n == "背包已满"), "{notices:?}");
}

#[test]
fn creative_digs_for_nothing_and_places_for_free() {
    let (items, _) = builtin().unwrap();
    let mut game = VoxelGame::open(None, 2026, cfg()).unwrap();
    let mut inv = game.bindings().creative_kit(&items, game.registry());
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
