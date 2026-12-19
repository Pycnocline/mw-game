use glam::Vec2;
use mw_items::{ItemStack, PlayerInv};
use mw_play::default_items;
use mw_play::{Mode, Pick, Survival, VoxelGame};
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

#[test]
fn creative_pick_selects_an_existing_slot_or_fills_the_current_or_next_empty_one() {
    let (items, _) = default_items().unwrap();
    let (dirt, stone) = (items.id("dirt").unwrap(), items.id("stone").unwrap());
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    inv.inv.set(2, Some(ItemStack::new(dirt, 5)));
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Creative,
    };
    // 快捷栏里已有：只切换，数量不变。
    assert_eq!(s.pick(dirt), Pick::Selected(2));
    assert_eq!(s.inv.selected, 2);
    assert_eq!(s.inv.inv.get(2).unwrap().count, 5);
    // 当前格非空：放进第一个空格，并选中它。
    assert_eq!(s.pick(stone), Pick::Created(0));
    assert_eq!(s.inv.selected, 0);
    assert_eq!(s.inv.inv.get(0).unwrap().count, items.max_stack(stone));
    // 当前格是空的就放当前格。
    s.inv.select(5);
    let glass = items.id("iron_ingot").unwrap();
    assert_eq!(s.pick(glass), Pick::Created(5));
}

#[test]
fn creative_pick_replaces_the_current_slot_when_the_hotbar_is_full() {
    let (items, _) = default_items().unwrap();
    let (dirt, stone) = (items.id("dirt").unwrap(), items.id("stone").unwrap());
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    for i in 0..9 {
        inv.inv.set(i, Some(ItemStack::new(dirt, 1)));
    }
    inv.select(4);
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Creative,
    };
    assert_eq!(s.pick(stone), Pick::Created(4));
    assert_eq!(s.inv.inv.get(4).unwrap().item, stone);
    assert_eq!(s.inv.inv.get(3).unwrap().item, dirt);
}

#[test]
fn survival_pick_only_moves_what_the_backpack_has() {
    let (items, _) = default_items().unwrap();
    let (dirt, stone) = (items.id("dirt").unwrap(), items.id("stone").unwrap());
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    inv.inv.set(0, Some(ItemStack::new(dirt, 3)));
    inv.inv.set(12, Some(ItemStack::new(stone, 7)));
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    // 背包里有：和当前格互换。
    assert_eq!(s.pick(stone), Pick::Swapped);
    assert_eq!(s.inv.inv.get(0).unwrap().item, stone);
    assert_eq!(s.inv.inv.get(12).unwrap().item, dirt);
    // 快捷栏里已有：只切换。
    assert_eq!(s.pick(stone), Pick::Selected(0));
    // 没有：什么也不变。
    let glass = items.id("iron_ingot").unwrap();
    assert_eq!(s.pick(glass), Pick::Missing);
    assert_eq!(s.inv.inv.get(0).unwrap().item, stone);
}

#[test]
fn the_middle_click_target_is_the_block_in_front_and_a_nearer_drop_wins() {
    let (items, _) = default_items().unwrap();
    let mut game = VoxelGame::open(None, 2026, cfg()).unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Creative,
    };
    for _ in 0..300 {
        game.frame_with(&FrameInput::default(), 0.016, &mut s);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let look = FrameInput {
        mouse_delta: Vec2::new(0., 4000.),
        ..FrameInput::default()
    };
    let out = game.frame_with(&look, 0.016, &mut s);
    let eye = out.camera.eye.to_array();
    let dir = game.player().look.direction().to_array();
    assert!(out.target.is_some(), "低头看脚下有目标方块");
    let block_item = game
        .pick_target(out.target, eye, dir)
        .expect("脚下的方块有对应物品");
    assert_eq!(game.pick_look(&mut s, out.target, eye, dir), None);
    assert_eq!(s.inv.inv.get(s.inv.selected).unwrap().item, block_item);
    // 目标正前方放一个更近的掉落物：改取掉落物的物品。
    let iron = items.id("iron_ingot").unwrap();
    let near = [
        eye[0] + dir[0] * 0.6,
        eye[1] + dir[1] * 0.6,
        eye[2] + dir[2] * 0.6,
    ];
    game.drop_item(near, ItemStack::new(iron, 1), 64, 0.0);
    assert_eq!(game.pick_target(out.target, eye, dir), Some(iron));
    // 看向天空：没有目标，不选取。
    assert_eq!(game.pick_target(None, eye, [0.0, 1.0, 0.0]), None);
}

#[test]
fn middle_click_on_water_or_lava_picks_the_matching_bucket() {
    use mw_world::{BlockPos, BlockRegistry};
    let (items, _) = default_items().unwrap();
    let mut game = VoxelGame::open(None, 2026, cfg()).unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Creative,
    };
    for _ in 0..300 {
        game.frame_with(&FrameInput::default(), 0.016, &mut s);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let look = FrameInput {
        mouse_delta: Vec2::new(0., 4000.),
        ..FrameInput::default()
    };
    let out = game.frame_with(&look, 0.0, &mut s);
    let (eye, dir) = (out.camera.eye, game.player().look.direction());
    let p = eye + dir * 1.2;
    let spot = BlockPos::new(p.x.floor() as i32, p.y.floor() as i32, p.z.floor() as i32);
    let (eye, dir) = (eye.to_array(), dir.to_array());
    for (block, bucket) in [("base:water", "bucket_water"), ("base:lava", "bucket_lava")] {
        let id = game.registry().lookup(block).unwrap();
        game.set_block(spot, id);
        let want = items.id(bucket).unwrap();
        assert_eq!(
            game.pick_target(out.target, eye, dir),
            Some(want),
            "{block}"
        );
    }
    // 创造模式中键取到桶放进手里。
    assert_eq!(game.pick_look(&mut s, out.target, eye, dir), None);
    let held = s.inv.inv.get(s.inv.selected).unwrap();
    assert_eq!(held.item, items.id("bucket_lava").unwrap());
}
