//! 火焰认矿：矿石不消耗、泥土消耗一块，火按矿依次变色，到时变回来，存档里不留颜色。

use glam::Vec2;
use mw_items::{ItemRegistry, ItemStack, PlayerInv};
use mw_play::{default_items, Mode, Survival, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::environment::TimeOfDay;
use mw_world::{BlockPos, BlockRegistry};
use std::path::PathBuf;

fn open(dir: Option<PathBuf>) -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    VoxelGame::open(dir, 2026, cfg).unwrap()
}

fn wait(game: &mut VoxelGame, s: &mut Survival, frames: usize) -> Vec<String> {
    (0..frames)
        .flat_map(|_| game.frame_with(&FrameInput::default(), 0.1, s).notices)
        .collect()
}

/// 等区块载好，低头看脚下，在视线上摆一堆篝火。
fn light(game: &mut VoxelGame, s: &mut Survival) -> BlockPos {
    for _ in 0..300 {
        game.frame_with(&FrameInput::default(), 0.016, s);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let look = FrameInput {
        mouse_delta: Vec2::new(0., 4000.),
        ..FrameInput::default()
    };
    let out = game.frame_with(&look, 0.0, s);
    let p = out.camera.eye.as_vec3() + game.player().look.direction() * 1.2;
    let at = BlockPos::new(p.x.floor() as i32, p.y.floor() as i32, p.z.floor() as i32);
    put(game, at, "base:campfire");
    at
}

fn put(game: &mut VoxelGame, at: BlockPos, name: &str) {
    let id = game.registry().lookup(name).unwrap();
    game.set_block(at, id).unwrap();
}

fn name(game: &VoxelGame, at: BlockPos) -> String {
    let id = game.block(at).unwrap();
    game.registry().def(id).unwrap().name.clone()
}

fn throw(game: &mut VoxelGame, s: &mut Survival) -> Vec<String> {
    let click = FrameInput {
        use_pressed: true,
        ..FrameInput::default()
    };
    game.frame_with(&click, 0.0, s).notices
}

fn hold(s: &mut Survival, items: &ItemRegistry, key: &str, count: u32) {
    let id = items.id(key).unwrap();
    s.inv.inv.set(0, Some(ItemStack::new(id, count)));
}

fn count(s: &Survival) -> u32 {
    s.inv.inv.get(0).map_or(0, |x| x.count)
}

/// 清掉篝火附近天然的矿，让结果只由测试摆的矿决定。
fn clear_ores(game: &mut VoxelGame, at: BlockPos) {
    let stone = game.registry().lookup("base:stone").unwrap();
    let ores: Vec<_> = mw_sandbox::campfire::FLAMES
        .iter()
        .filter_map(|f| game.registry().lookup(f.ore_block))
        .collect();
    for y in -48..=0 {
        for z in -16..=16 {
            for x in -16..=16 {
                let p = at.offset([x, y, z]);
                if game.block(p).is_some_and(|b| ores.contains(&b)) {
                    game.set_block(p, stone);
                }
            }
        }
    }
}

#[test]
fn ore_and_soil_colour_the_fire_and_it_fades_back() {
    let (items, _) = default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let mut game = open(None);
    let at = light(&mut game, &mut s);

    hold(&mut s, &items, "copper_ore", 2);
    assert_eq!(throw(&mut game, &mut s).len(), 1);
    assert_eq!(name(&game, at), "base:campfire_copper");
    assert_eq!(count(&s), 2, "矿石不消耗");
    wait(&mut game, &mut s, 60);
    assert_eq!(name(&game, at), "base:campfire");

    clear_ores(&mut game, at);
    hold(&mut s, &items, "dirt", 3);
    throw(&mut game, &mut s);
    assert_eq!(name(&game, at), "base:campfire", "下面没有矿，火不变色");
    assert_eq!(count(&s), 2, "撒掉一块泥土");

    put(&mut game, at.offset([3, -4, 0]), "base:ore_tin");
    put(&mut game, at.offset([4, -4, 0]), "base:ore_tin");
    put(&mut game, at.offset([0, -5, 3]), "base:ore_copper");
    throw(&mut game, &mut s);
    assert_eq!(name(&game, at), "base:campfire_tin", "多的先显色");
    let notes = wait(&mut game, &mut s, 55);
    assert_eq!(name(&game, at), "base:campfire_copper", "再轮到少的");
    assert_eq!(notes.len(), 1);
    wait(&mut game, &mut s, 55);
    assert_eq!(name(&game, at), "base:campfire");
}

#[test]
fn a_coloured_fire_is_saved_as_a_plain_one() {
    let dir = std::env::temp_dir().join(format!("mw-campfire-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (items, _) = default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let mut game = open(Some(dir.clone()));
    let at = light(&mut game, &mut s);
    hold(&mut s, &items, "iron_ore", 1);
    throw(&mut game, &mut s);
    assert_eq!(name(&game, at), "base:campfire_iron");
    game.save().unwrap();
    drop(game);
    let mut game = open(Some(dir.clone()));
    for _ in 0..300 {
        game.frame_with(&FrameInput::default(), 0.016, &mut s);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert_eq!(name(&game, at), "base:campfire");
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn resting_by_the_fire_at_night_reaches_dawn_and_keeps_the_respawn_point() {
    let (items, _) = default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let mut game = open(None);
    light(&mut game, &mut s);
    let home = game.respawn_point();
    assert!(!game.environment_view().is_night);
    throw(&mut game, &mut s);
    assert!(!game.environment_view().is_night);
    game.set_time_of_day(TimeOfDay::Midnight);
    assert!(game.environment_view().is_night);
    assert_eq!(throw(&mut game, &mut s).len(), 1);
    assert!(!game.environment_view().is_night);
    assert_eq!(game.respawn_point(), home);
    assert_eq!(game.respawn_bed(), None);
}
