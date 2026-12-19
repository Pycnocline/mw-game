//! 工具等级、挖掘速度与采集门槛的端到端无头测试。

use glam::Vec2;
use mw_items::{ItemStack, PlayerInv};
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

fn total(p: &PlayerInv) -> u32 {
    p.inv.slots().iter().flatten().map(|s| s.count).sum()
}

fn settle(game: &mut VoxelGame, s: &mut Survival) {
    for _ in 0..300 {
        game.frame_with(&FrameInput::default(), 0.016, s);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

/// 低头瞄准脚下那一格并返回其坐标。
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

/// 重置位置与挖掘状态并连续挖开 `at` 处的指定方块，返回耗时步数与总物品增量。
fn mine_target(
    game: &mut VoxelGame,
    s: &mut Survival,
    at: BlockPos,
    block_name: &str,
    tool_key: Option<&str>,
) -> (u32, u32) {
    let block = game.registry().lookup(block_name).unwrap();
    game.set_block(at, block);
    let stand = glam::Vec3::new(at.x as f32 + 0.5, at.y as f32 + 1.0, at.z as f32 + 0.5);
    game.player_mut().teleport(stand);
    s.inv.inv.set(0, None);
    for slot in 1..s.inv.inv.len() {
        s.inv.inv.set(slot, None);
    }
    if let Some(key) = tool_key {
        let id = s.items.id(key).unwrap();
        s.inv.inv.set(0, Some(ItemStack::new(id, 1)));
    }
    // 松手一帧清理上一个目标的冷却与进度，并让已有掉落物先结算拾取。
    game.frame_with(&FrameInput::default(), 0.5, s);
    let before_all = total(s.inv) + game.loose_items().map(|d| d.count).sum::<u32>();
    let attack = FrameInput {
        attack_held: true,
        ..FrameInput::default()
    };
    let dt = 0.01;
    let mut ticks = 0u32;
    while ticks < 2000 {
        ticks += 1;
        game.frame_with(&attack, dt, s);
        if game.block(at) == Some(AIR) {
            break;
        }
    }
    assert_eq!(game.block(at), Some(AIR), "{block_name} with {tool_key:?}");
    let after_all = total(s.inv) + game.loose_items().map(|d| d.count).sum::<u32>();
    (ticks, after_all.saturating_sub(before_all))
}

#[test]
fn pickaxe_tiers_speed_up_mining_monotonically() {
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
    let at = look_down(&mut game, &mut s);

    let (t_wood, _) = mine_target(&mut game, &mut s, at, "base:stone", Some("wooden_pick"));
    let (t_copper, _) = mine_target(&mut game, &mut s, at, "base:stone", Some("copper_pick"));
    let (t_iron, _) = mine_target(&mut game, &mut s, at, "base:stone", Some("iron_pick"));
    assert!(
        t_wood > t_copper && t_copper > t_iron,
        "预期木镐 > 铜镐 > 铁镐用时，实际 {t_wood}, {t_copper}, {t_iron}"
    );
}

#[test]
fn stone_and_ores_enforce_harvest_tier_for_drops() {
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
    let at = look_down(&mut game, &mut s);

    // 岩石：徒手不掉落，木镐掉落。
    let (_, gained) = mine_target(&mut game, &mut s, at, "base:stone", None);
    assert_eq!(gained, 0, "徒手挖岩石不应掉落");
    let (_, gained) = mine_target(&mut game, &mut s, at, "base:stone", Some("wooden_pick"));
    assert!(gained >= 1, "木镐挖岩石应掉落");

    // 煤矿（T1）：徒手不掉落，木镐掉落。
    let (_, gained) = mine_target(&mut game, &mut s, at, "base:ore_coal", None);
    assert_eq!(gained, 0, "徒手挖煤矿不应掉落");
    let (_, gained) = mine_target(&mut game, &mut s, at, "base:ore_coal", Some("wooden_pick"));
    assert!(gained >= 1, "木镐挖煤矿应掉落");

    // 铁矿（T2）：木镐不掉落，铜镐掉落。
    let (_, gained) = mine_target(&mut game, &mut s, at, "base:ore_iron", Some("wooden_pick"));
    assert_eq!(gained, 0, "木镐挖铁矿不应掉落");
    let (_, gained) = mine_target(&mut game, &mut s, at, "base:ore_iron", Some("copper_pick"));
    assert!(gained >= 1, "铜镐挖铁矿应掉落");

    // 镍矿（T3）：铜镐不掉落，铁镐掉落。
    let (_, gained) = mine_target(
        &mut game,
        &mut s,
        at,
        "base:ore_nickel",
        Some("copper_pick"),
    );
    assert_eq!(gained, 0, "铜镐挖镍矿不应掉落");
    let (_, gained) = mine_target(&mut game, &mut s, at, "base:ore_nickel", Some("iron_pick"));
    assert!(gained >= 1, "铁镐挖镍矿应掉落");
}

#[test]
fn creative_still_breaks_instantly_without_drops() {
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
    let at = look_down(&mut game, &mut s);
    let nickel = game.registry().lookup("base:ore_nickel").unwrap();
    game.set_block(at, nickel);
    let attack = FrameInput {
        attack_held: true,
        ..FrameInput::default()
    };
    game.frame_with(&attack, 0.016, &mut s);
    assert_eq!(game.block(at), Some(AIR), "创造模式一帧挖开高阶矿石");
    assert_eq!(total(s.inv), 0);
    assert_eq!(game.loose_items().count(), 0);
}
