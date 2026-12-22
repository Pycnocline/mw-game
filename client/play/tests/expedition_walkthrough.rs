//! 废城地图走一趟（单机）：取维修间物资、搭齿轮线、交料复电、修泵排水、检修道开通。
#![cfg(feature = "factory")]

use glam::Vec3;
use mw_items::{ItemStack, PlayerInv};
use mw_play::{
    ChestStack, Mode, PackConfig, SiteValue, Survival, VoxelGame, WorldProfile, EXPEDITION_PRESET,
};
use mw_player::FrameInput;
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, AIR};
use std::path::Path;
use std::time::{Duration, Instant};

const Y: i32 = 65;

fn open(dir: &Path) -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 3,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::open_with_preset(
        &Models::default(),
        Some(dir.to_path_buf()),
        11,
        cfg,
        WorldProfile::stable(),
        PackConfig::default(),
        EXPEDITION_PRESET,
    )
    .unwrap();
    game.allow_flight(true);
    game.set_flying(true);
    game
}

fn frames(game: &mut VoxelGame, n: usize, dt: f32) {
    for _ in 0..n {
        game.frame(&FrameInput::default(), dt);
    }
}

/// 站到 `at` 南边两格处并等区块可读。
fn visit(game: &mut VoxelGame, at: BlockPos) {
    game.teleport(Vec3::new(at.x as f32 + 0.5, Y as f32, at.z as f32 + 2.5));
    let end = Instant::now() + Duration::from_secs(120);
    while (game.block(at).is_none() || !game.stream_is_idle()) && Instant::now() < end {
        game.frame(&FrameInput::default(), 0.02);
        std::thread::sleep(Duration::from_millis(2));
    }
    frames(game, 5, 0.05);
}

fn name_at(game: &VoxelGame, at: BlockPos) -> String {
    let id = game.block(at).expect("区块应已加载");
    if id == AIR {
        return "air".into();
    }
    game.registry().def(id).unwrap().name.clone()
}

fn row(game: &VoxelGame, p: BlockPos, key: &str) -> SiteValue {
    let page = game.site_page_at(p).expect("应有页面");
    let found = page.rows.into_iter().find(|r| r.0 == key);
    found.unwrap_or_else(|| panic!("没有行 {key}")).1
}

fn held(s: &Survival<'_>, key: &str) -> u32 {
    let id = s.items.id(key).unwrap();
    (0..s.inv.inv.len())
        .filter_map(|i| s.inv.inv.get(i))
        .filter(|x| x.item == id)
        .map(|x| x.count)
        .sum()
}

/// 用掉背包里的 `key` 共 `n` 件。
fn spend(s: &mut Survival<'_>, key: &str, mut n: u32) {
    assert!(held(s, key) >= n, "{key} 不够 {n}");
    let id = s.items.id(key).unwrap();
    for i in 0..s.inv.inv.len() {
        let Some(stack) = s.inv.inv.get(i).filter(|x| x.item == id) else {
            continue;
        };
        let cut = stack.count.min(n);
        n -= cut;
        let left = stack.count - cut;
        s.inv
            .inv
            .set(i, (left > 0).then(|| ItemStack::new(id, left)));
    }
}

fn gain(s: &mut Survival<'_>, key: &str, n: u32) {
    let id = s.items.id(key).unwrap();
    let slot = (0..s.inv.inv.len())
        .find(|&i| s.inv.inv.get(i).is_none())
        .expect("背包有空位");
    s.inv.inv.set(slot, Some(ItemStack::new(id, n)));
}

/// 取走箱里全部 `item`，返回件数。
fn drain(game: &mut VoxelGame, at: BlockPos, item: u32) -> u32 {
    let chest = game.chest_at(at).unwrap();
    let mut chest = chest.write().unwrap();
    std::iter::from_fn(|| chest.take(u32::MAX, &|i| i == item))
        .map(|x| x.count)
        .sum()
}

#[test]
fn one_trip_through_the_district() {
    let dir = std::env::temp_dir().join(format!("mw-expedition-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut game = open(&dir);
    let (items, _) = mw_play::default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let depot = BlockPos::new(-3, Y, -6);
    let locker = BlockPos::new(9, Y, -6);
    let pump = BlockPos::new(33, Y, -6);
    let lamp = BlockPos::new(28, 67, 3);
    let gate = BlockPos::new(20, Y, 0);
    let water = BlockPos::new(19, 64, 0);

    // 维修间：物资经出货盘取走，只有一份。
    visit(&mut game, locker);
    assert_eq!(name_at(&game, locker), "base:exp_locker");
    frames(&mut game, 20, 0.05);
    let page = game.site_page_at(locker).expect("物资柜页面");
    let takes: Vec<(String, u32)> = page
        .actions
        .iter()
        .filter_map(|a| mw_play::parse_take(&a.key))
        .map(|(i, n)| (i.to_owned(), n))
        .collect();
    assert_eq!(takes.len(), 10, "{takes:?}");
    for (item, n) in &takes {
        game.take_output(&mut s, locker, item, *n).unwrap();
    }
    frames(&mut game, 20, 0.05);
    let empty = row(&game, locker, "exp_locker");
    assert_eq!(empty, SiteValue::Key("locker_empty".into()));
    assert_eq!(held(&s, "iron_ingot"), 24);

    // 齿轮线：原料箱、管、冲压机、管、成品箱，发电机经电缆供电。
    let at = |x| BlockPos::new(x, Y, 6);
    let generator = BlockPos::new(2, Y, 8);
    visit(&mut game, at(2));
    for (pos, block, item) in [
        (at(0), "base:chest", "chest"),
        (at(1), "base:pipe_t0", "pipe"),
        (at(2), "base:press", "press"),
        (at(3), "base:pipe_t0", "pipe"),
        (at(4), "base:chest", "chest"),
        (BlockPos::new(2, Y, 7), "base:cable", "cable"),
        (generator, "base:generator", "generator"),
    ] {
        spend(&mut s, item, 1);
        let id = game.registry().lookup(block).unwrap();
        game.set_block(pos, id);
    }
    frames(&mut game, 10, 0.05);
    assert!(game.set_arrow(at(3), at(4)));
    spend(&mut s, "coal", 8);
    assert_eq!(game.industry().unwrap().add_fuel(generator, "coal", 8), 8);
    spend(&mut s, "iron_ingot", 10);
    let ingot = items.id("iron_ingot").unwrap();
    let gear = items.id("gear").unwrap().0;
    let source = game.chest_at(at(0)).unwrap();
    source.write().unwrap().give(ChestStack::new(ingot, 10));
    frames(&mut game, 600, 0.1);
    assert_eq!(drain(&mut game, at(4), gear), 5, "10 铁锭出 5 齿轮");
    gain(&mut s, "gear", 5);

    // 手工件：电路板。
    for (key, n) in [("iron_ingot", 1), ("wire", 2), ("glass", 1)] {
        spend(&mut s, key, n);
    }
    gain(&mut s, "circuit", 1);
    spend(&mut s, "wire", 2);
    gain(&mut s, "cable", 4);

    // 收货口：分批交，超额不收，交齐点灯。
    visit(&mut game, depot);
    assert_eq!(name_at(&game, lamp), "base:exp_lamp_off");
    game.put_input(&mut s, depot, "gear", 2).unwrap();
    assert_eq!(
        row(&game, depot, "exp_need_gear"),
        SiteValue::Text("2 / 3".into())
    );
    // 只差一件时交两件：只收差额。
    game.put_input(&mut s, depot, "gear", 2).unwrap();
    assert_eq!(held(&s, "gear"), 2);
    game.put_input(&mut s, depot, "cable", 4).unwrap();
    game.put_input(&mut s, depot, "circuit", 1).unwrap();
    visit(&mut game, lamp);
    frames(&mut game, 100, 0.1);
    assert_eq!(name_at(&game, lamp), "base:exp_lamp_on");

    // 泵站：交备件，抽水按游戏时间走，中途存读档不丢。
    visit(&mut game, pump);
    assert_eq!(
        row(&game, pump, "exp_pump"),
        SiteValue::Key("broken".into())
    );
    for _ in 0..4 {
        spend(&mut s, "iron_ingot", 1);
    }
    gain(&mut s, "iron_plate", 4);
    game.put_input(&mut s, pump, "iron_plate", 4).unwrap();
    game.put_input(&mut s, pump, "gear", 2).unwrap();
    game.put_input(&mut s, pump, "wire", 4).unwrap();
    frames(&mut game, 300, 0.1);
    assert_eq!(
        row(&game, pump, "exp_pump"),
        SiteValue::Key("pumping".into())
    );
    let mid = row(&game, pump, "exp_water");
    game.save().unwrap();
    drop(game);
    let mut game = open(&dir);
    visit(&mut game, pump);
    assert_eq!(
        row(&game, pump, "exp_pump"),
        SiteValue::Key("pumping".into())
    );
    let SiteValue::Text(after) = row(&game, pump, "exp_water") else {
        panic!("水位应是数字");
    };
    let SiteValue::Text(mid) = mid else {
        panic!("水位应是数字");
    };
    let (mid, after): (u32, u32) = (mid.parse().unwrap(), after.parse().unwrap());
    assert!(
        mid < 1200 && after <= mid,
        "读档后水位不回满：{mid} -> {after}"
    );
    visit(&mut game, gate);
    assert_eq!(name_at(&game, gate), "base:exp_sluice");
    assert_eq!(name_at(&game, water), "base:water");
    frames(&mut game, 1000, 0.1);
    assert_eq!(name_at(&game, gate), "air");
    assert_eq!(name_at(&game, water), "air");
    visit(&mut game, pump);
    assert_eq!(row(&game, pump, "exp_pump"), SiteValue::Key("open".into()));
    drop(game);
    let _ = std::fs::remove_dir_all(dir);
}
