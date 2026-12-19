use glam::Vec2;
use mw_items::{ItemStack, PlayerInv};
use mw_play::default_items;
use mw_play::{Mode, Survival, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry};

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

fn right_click(game: &mut VoxelGame, s: &mut Survival) {
    let click = FrameInput {
        use_pressed: true,
        ..FrameInput::default()
    };
    game.frame_with(&click, 0.0, s);
}

/// 低头看脚下，返回视线上 `t` 格处的格。
fn cell_ahead(game: &mut VoxelGame, s: &mut Survival, t: f32) -> BlockPos {
    let look = FrameInput {
        mouse_delta: Vec2::new(0., 4000.),
        ..FrameInput::default()
    };
    let out = game.frame_with(&look, 0.0, s);
    let (eye, dir) = (out.camera.eye, game.player().look.direction());
    let p = eye + dir * t;
    BlockPos::new(p.x.floor() as i32, p.y.floor() as i32, p.z.floor() as i32)
}

#[test]
fn an_empty_bucket_scoops_a_source_and_a_full_one_places_it_back() {
    let (items, _) = default_items().unwrap();
    let mut game = VoxelGame::open(None, 2026, cfg()).unwrap();
    let (bucket, water) = (
        items.id("bucket").unwrap(),
        items.id("bucket_water").unwrap(),
    );
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    inv.inv.set(0, Some(ItemStack::new(bucket, 3)));
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    settle(&mut game, &mut s);
    let spot = cell_ahead(&mut game, &mut s, 1.2);
    let source = game.registry().lookup("base:water").expect("世界里有水");
    game.set_block(spot, source);
    right_click(&mut game, &mut s);
    assert_eq!(game.block(spot), Some(mw_world::AIR), "水源被舀走");
    assert_eq!(s.inv.inv.get(0).unwrap().count, 2, "空桶少一个");
    let full = (0..s.inv.inv.len()).find_map(|i| s.inv.inv.get(i).filter(|x| x.item == water));
    assert_eq!(full.map(|x| x.count), Some(1), "背包里多了一桶水");
    // 手持水桶对着脚下的地面放：地面上方出现水源，水桶换回空桶。
    let slot = (0..s.inv.inv.len()).find(|&i| s.inv.inv.get(i).is_some_and(|x| x.item == water));
    s.inv.inv.set(0, s.inv.inv.get(slot.unwrap()));
    s.inv.inv.set(slot.unwrap(), None);
    right_click(&mut game, &mut s);
    assert_eq!(game.block(spot), Some(source), "脚下地面上方放出水源");
    assert_eq!(
        s.inv.inv.get(0).map(|x| x.item),
        Some(bucket),
        "水桶变回空桶"
    );
}

#[test]
fn creative_buckets_are_not_used_up_and_other_fluids_are_left_alone() {
    let (items, _) = default_items().unwrap();
    let mut game = VoxelGame::open(None, 2026, cfg()).unwrap();
    let (bucket, lava) = (
        items.id("bucket").unwrap(),
        items.id("bucket_lava").unwrap(),
    );
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    inv.inv.set(0, Some(ItemStack::new(bucket, 1)));
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Creative,
    };
    settle(&mut game, &mut s);
    let spot = cell_ahead(&mut game, &mut s, 1.2);
    let source = game.registry().lookup("base:lava").expect("世界里有熔岩");
    game.set_block(spot, source);
    right_click(&mut game, &mut s);
    assert_eq!(game.block(spot), Some(mw_world::AIR), "创造模式也能舀");
    assert_eq!(s.inv.inv.get(0).unwrap().item, bucket, "创造模式桶不变");
    // 满熔岩桶放下后，桶仍是满的。
    s.inv.inv.set(0, Some(ItemStack::new(lava, 1)));
    right_click(&mut game, &mut s);
    assert_eq!(s.inv.inv.get(0).unwrap().item, lava);
    // 氢气桶（仅在工厂包内）不会往世界里放东西。
    if let Some(hydrogen) = items.id("bucket_hydrogen") {
        s.inv.inv.set(0, Some(ItemStack::new(hydrogen, 1)));
        right_click(&mut game, &mut s);
        assert_eq!(s.inv.inv.get(0).unwrap().item, hydrogen);
    }
}

#[test]
fn right_clicking_a_chest_with_a_water_bucket_only_opens_the_chest() {
    let (items, _) = default_items().unwrap();
    let mut game = VoxelGame::open(None, 2026, cfg()).unwrap();
    let water = items.id("bucket_water").unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    inv.inv.set(0, Some(ItemStack::new(water, 1)));
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    settle(&mut game, &mut s);
    let look = FrameInput {
        mouse_delta: Vec2::new(0., 4000.),
        ..FrameInput::default()
    };
    let hit = game
        .frame_with(&look, 0.0, &mut s)
        .target
        .expect("看着脚下方块");
    let chest_pos = BlockPos::new(hit.cell.x, hit.cell.y, hit.cell.z);
    let above = BlockPos::new(hit.cell.x, hit.cell.y + 1, hit.cell.z);
    let chest = game.registry().lookup("base:chest").unwrap();
    game.set_block(chest_pos, chest);
    game.set_block(above, mw_world::AIR);
    let out = game.frame_with(
        &FrameInput {
            use_pressed: true,
            ..FrameInput::default()
        },
        0.0,
        &mut s,
    );
    assert_eq!(out.chest, Some(chest_pos), "右键箱子应当打开箱子");
    assert_eq!(
        game.block(above),
        Some(mw_world::AIR),
        "打开箱子时不应同时倒水"
    );
    assert_eq!(
        s.inv.inv.get(0).map(|x| x.item),
        Some(water),
        "打开箱子时不应消耗水桶"
    );
}
