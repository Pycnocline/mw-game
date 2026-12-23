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

fn open_looking_down() -> (VoxelGame, mw_items::ItemRegistry, PlayerInv) {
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
    game.frame_with(&look, 0.016, &mut s);
    (game, items, inv)
}

#[test]
fn picked_existing_hotbar_slot_persists_across_subsequent_frames() {
    let (mut game, items, mut inv) = open_looking_down();
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let out = game.frame_with(&FrameInput::default(), 0.0, &mut s);
    let (eye, dir) = (
        out.camera.eye.to_array(),
        game.player().look.direction().to_array(),
    );
    let target_item = game.pick_target(out.target, eye, dir).expect("脚下有方块");
    // 物品放在第 5 格（索引 4），当前选中第 1 格（索引 0）。
    s.inv.inv.set(4, Some(ItemStack::new(target_item, 9)));
    s.inv.select(0);
    assert_eq!(game.pick_look(&mut s, out.target, eye, dir), None);
    assert_eq!((s.inv.selected, game.player().hotbar.selected()), (4, 4));
    for _ in 0..3 {
        game.frame_with(&FrameInput::default(), 0.016, &mut s);
        assert_eq!((s.inv.selected, game.player().hotbar.selected()), (4, 4));
    }
}

#[test]
fn creative_pick_into_empty_slot_persists_across_subsequent_frames() {
    let (mut game, items, mut inv) = open_looking_down();
    let stone = items.id("stone").unwrap();
    inv.inv.set(0, Some(ItemStack::new(stone, 1)));
    inv.select(0);
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Creative,
    };
    let out = game.frame_with(&FrameInput::default(), 0.0, &mut s);
    let (eye, dir) = (
        out.camera.eye.to_array(),
        game.player().look.direction().to_array(),
    );
    let want = game.pick_target(out.target, eye, dir).expect("脚下有方块");
    assert_ne!(want, stone, "避免命中已占用的第 1 格");
    assert_eq!(game.pick_look(&mut s, out.target, eye, dir), None);
    assert_eq!((s.inv.selected, game.player().hotbar.selected()), (1, 1));
    assert_eq!(s.inv.inv.get(1).unwrap().item, want);
    for _ in 0..3 {
        game.frame_with(&FrameInput::default(), 0.016, &mut s);
        assert_eq!((s.inv.selected, game.player().hotbar.selected()), (1, 1));
        assert_eq!(s.inv.inv.get(1).unwrap().item, want);
    }
}

#[test]
fn survival_pick_missing_returns_missing_notice() {
    let (mut game, items, mut inv) = open_looking_down();
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let out = game.frame_with(&FrameInput::default(), 0.0, &mut s);
    let (eye, dir) = (
        out.camera.eye.to_array(),
        game.player().look.direction().to_array(),
    );
    assert!(game.pick_look(&mut s, out.target, eye, dir).is_some());
}

#[cfg(feature = "farm")]
#[test]
fn crop_growth_stages_pick_as_their_seed_and_are_not_placeable() {
    use mw_world::BlockRegistry;
    let (items, _) = default_items().unwrap();
    let game = VoxelGame::open(None, 2026, cfg()).unwrap();
    let seed = items.id("seed_wheat").expect("小麦种子");
    assert_eq!(game.bindings().block_of(seed), None);
    for stage in 1..=4 {
        let name = format!("base:crop_wheat_s{stage}");
        let id = game.registry().lookup(&name).expect(&name);
        assert_eq!(game.bindings().item_of(id), Some(seed), "{name}");
    }
}

#[test]
fn glow_variants_pick_as_their_base_block_item() {
    use mw_world::{BlockId, BlockRegistry};
    let (items, _) = default_items().unwrap();
    let game = VoxelGame::open(None, 2026, cfg()).unwrap();
    let checked = (1..game.registry().len() as u32)
        .filter_map(|raw| {
            let id = BlockId(raw);
            let def = game.registry().def(id)?;
            let base = mw_world::glow::base_name(&def.name);
            let own = def
                .name
                .strip_prefix("base:")
                .is_some_and(|k| items.id(k).is_some());
            // 同名独立物品（如辉光玻璃 `vault_glass_lit`）保留自身映射。
            if base == def.name || own {
                return None;
            }
            let want = game.bindings().item_of(game.registry().lookup(base)?)?;
            assert_eq!(game.bindings().item_of(id), Some(want), "{}", def.name);
            Some(())
        })
        .count();
    assert!(checked > 0, "应至少核对一个发光变体");
}
