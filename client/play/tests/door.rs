//! 可制作、可开关的两格高木门端到端与支撑清理测试。
//! 本文件在 `--no-default-features` 与默认特性下均参与编译与执行。

use glam::{IVec3, Vec2, Vec3};
use mw_items::{Grid, ItemStack, PlayerInv};
use mw_play::{
    default_items, place_door, toggle_door, DoorIds, Mode, PackConfig, Survival, VoxelGame,
};
use mw_player::{FrameInput, Medium, VoxelView, WorldView};
use mw_stream::StreamConfig;
use mw_world::{BlockAccess, BlockPos, BlockRegistry, Chunk, World, AIR};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

static SEQ: AtomicU64 = AtomicU64::new(0);

fn temp_dir(tag: &str) -> PathBuf {
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("mw-play-door-{tag}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn cfg() -> StreamConfig {
    StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    }
}

fn step_frames(game: &mut VoxelGame, n: usize) {
    for _ in 0..n {
        game.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

fn settle_with(game: &mut VoxelGame, s: &mut Survival) {
    for _ in 0..300 {
        game.frame_with(&FrameInput::default(), 0.016, s);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

fn door_count(game: &VoxelGame, inv: &PlayerInv) -> u32 {
    let id = game.items().id("wooden_door").unwrap();
    let bags = inv.inv.slots().iter().flatten();
    let in_inv: u32 = bags.filter(|s| s.item == id).map(|s| s.count).sum();
    let loose: u32 = game
        .loose_items()
        .filter(|d| d.item == id.0)
        .map(|d| d.count)
        .sum();
    in_inv + loose
}

fn aim_at(game: &mut VoxelGame, target: BlockPos) {
    let eye = game.player().body.pos + Vec3::Y * game.player().cfg.eye_height;
    // 瞄实际形状的中心：门、半砖这类薄方块，格子中心处可能是空的。
    let (min, max) = game.outline_groups([target.x, target.y, target.z])[0][0];
    let mid = Vec3::from(min).lerp(Vec3::from(max), 0.5);
    let dir =
        (Vec3::new(target.x as f32, target.y as f32, target.z as f32) + mid - eye).normalize();
    game.player_mut().look.yaw = dir.x.atan2(-dir.z);
    game.player_mut().look.pitch = dir.y.clamp(-1.0, 1.0).asin();
}

#[test]
fn wooden_door_crafts_in_workbench_and_not_in_hand_grid() {
    let (items, recipes) = default_items().unwrap();
    let plank = items.id("plank").unwrap();
    let door = items.id("wooden_door").unwrap();
    assert_eq!(items.get(door).name, "木门");
    assert_eq!(items.get(door).max_stack, 16);

    let mut bench = Grid::new(3, 3);
    for slot in [0, 1, 3, 4, 6, 7] {
        bench.cells.set(slot, Some(ItemStack::new(plank, 1)));
    }
    assert_eq!(bench.craft_once(&recipes), Some(ItemStack::new(door, 1)));

    let mut hand = Grid::new(2, 2);
    for slot in 0..4 {
        hand.cells.set(slot, Some(ItemStack::new(plank, 1)));
    }
    assert_ne!(
        hand.find(&recipes).map(|r| r.id.as_str()),
        Some("wooden_door")
    );
}

#[test]
fn door_placement_checks_support_clearance_and_collision_properties() {
    let game = VoxelGame::open_with_packs(
        &Default::default(),
        None,
        7,
        cfg(),
        Default::default(),
        PackConfig::sandbox_only(),
    )
    .unwrap();
    let reg = game.registry();
    let ids = DoorIds::lookup(reg).expect("纯沙盒也应注册木门方块");
    let stone = reg.lookup("base:stone").unwrap();

    let mut world = World::default();
    let base = BlockPos::new(0, 10, 0);
    for dy in -1..=3 {
        world.insert_chunk(base.offset([0, dy, 0]).chunk(), Chunk::filled(AIR));
    }
    assert!(!place_door(&mut world, reg, base, |_| false));
    world.set_block(base.offset([0, -1, 0]), stone);
    world.set_block(base.offset([0, 1, 0]), stone);
    assert!(!place_door(&mut world, reg, base, |_| false));
    world.set_block(base.offset([0, 1, 0]), AIR);
    assert!(!place_door(&mut world, reg, base, |p| p == base));
    assert!(!place_door(&mut world, reg, base, |p| p == base.offset([0, 1, 0])));
    assert!(place_door(&mut world, reg, base, |_| false));
    assert_eq!(world.block(base), Some(ids.lower_closed));
    assert_eq!(world.block(base.offset([0, 1, 0])), Some(ids.upper_closed));

    let view = WorldView::new(&world, reg);
    assert!(reg.is_solid(ids.lower_closed) && reg.is_solid(ids.upper_closed));
    assert_eq!(view.medium(IVec3::new(0, 10, 0)), Medium::Solid);
    assert_eq!(view.medium(IVec3::new(0, 11, 0)), Medium::Solid);
    assert!(view.usable(IVec3::new(0, 10, 0)) && view.usable(IVec3::new(0, 11, 0)));

    assert_eq!(
        toggle_door(&mut world, reg, base.offset([0, 1, 0])),
        Some(true)
    );
    assert_eq!(world.block(base), Some(ids.lower_open));
    assert_eq!(world.block(base.offset([0, 1, 0])), Some(ids.upper_open));
    let view = WorldView::new(&world, reg);
    assert!(!reg.is_solid(ids.lower_open) && !reg.is_solid(ids.upper_open));
    assert_eq!(view.medium(IVec3::new(0, 10, 0)), Medium::Air);
    assert_eq!(view.medium(IVec3::new(0, 11, 0)), Medium::Air);
    assert!(view.selectable(IVec3::new(0, 10, 0)) && view.selectable(IVec3::new(0, 11, 0)));

    assert_eq!(toggle_door(&mut world, reg, base), Some(false));
    assert_eq!(world.block(base), Some(ids.lower_closed));
    assert_eq!(world.block(base.offset([0, 1, 0])), Some(ids.upper_closed));
}

#[test]
fn right_click_place_toggle_break_support_cleanup_and_save_reload() {
    let dir = temp_dir("lifecycle");
    let (items, _) = mw_sandbox::builtin().unwrap();
    let (door_pos, ids) = {
        let mut game = VoxelGame::open_with_packs(
            &Default::default(),
            Some(dir.clone()),
            2026,
            cfg(),
            Default::default(),
            PackConfig::sandbox_only(),
        )
        .unwrap();
        let mut inv = PlayerInv::new();
        inv.sync(&items);
        let mut s = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Survival,
        };
        settle_with(&mut game, &mut s);
        let ids = DoorIds::lookup(game.registry()).unwrap();
        let stone = game.registry().lookup("base:stone").unwrap();

        let look_down = FrameInput {
            mouse_delta: Vec2::new(0., 4000.),
            ..FrameInput::default()
        };
        let floor = game
            .frame_with(&look_down, 0.016, &mut s)
            .target
            .unwrap()
            .cell;
        let floor_pos = BlockPos::new(floor.x, floor.y, floor.z);
        let door_pos = floor_pos.offset([0, 1, 0]);
        let upper_pos = door_pos.offset([0, 1, 0]);
        let beside = floor_pos.offset([2, 0, 0]);
        for p in [floor_pos, floor_pos.offset([1, 0, 0]), beside] {
            game.set_block(p, stone);
        }
        for p in [
            door_pos,
            upper_pos,
            floor_pos.offset([1, 1, 0]),
            floor_pos.offset([1, 2, 0]),
        ] {
            game.set_block(p, AIR);
        }
        game.player_mut().teleport(Vec3::new(
            beside.x as f32 + 0.5,
            beside.y as f32 + 1.0,
            beside.z as f32 + 0.5,
        ));
        let door_item = items.id("wooden_door").unwrap();
        s.inv.inv.set(0, Some(ItemStack::new(door_item, 2)));
        s.inv.select(0);
        game.frame_with(&FrameInput::default(), 0.016, &mut s);

        // 上格被占时右键放门应失败且不消耗物品。
        game.set_block(upper_pos, stone);
        aim_at(&mut game, floor_pos);
        let use_press = FrameInput {
            use_pressed: true,
            ..FrameInput::default()
        };
        game.frame_with(&use_press, 0.016, &mut s);
        assert_eq!(game.block(door_pos), Some(AIR));
        assert_eq!(s.inv.inv.get(0).unwrap().count, 2);

        // 清空上格后右键放门成功，消耗 1 件并同时放置上下两半。
        game.set_block(upper_pos, AIR);
        aim_at(&mut game, floor_pos);
        game.frame_with(&use_press, 0.016, &mut s);
        assert_eq!(game.block(door_pos), Some(ids.lower_closed));
        assert_eq!(game.block(upper_pos), Some(ids.upper_closed));
        assert_eq!(s.inv.inv.get(0).unwrap().count, 1);

        // 右键下半格打开两半，再右键上半格关闭两半，再打开用于后续拆门测试。
        aim_at(&mut game, door_pos);
        game.frame_with(&use_press, 0.016, &mut s);
        assert_eq!(game.block(door_pos), Some(ids.lower_open));
        assert_eq!(game.block(upper_pos), Some(ids.upper_open));
        aim_at(&mut game, upper_pos);
        game.frame_with(&use_press, 0.016, &mut s);
        assert_eq!(game.block(door_pos), Some(ids.lower_closed));
        assert_eq!(game.block(upper_pos), Some(ids.upper_closed));
        // 关上后门扇换了位置，重新瞄准。
        aim_at(&mut game, upper_pos);
        game.frame_with(&use_press, 0.016, &mut s);
        assert_eq!(game.block(door_pos), Some(ids.lower_open));
        assert_eq!(game.block(upper_pos), Some(ids.upper_open));

        // 挖掉上半格，清除两格且只掉落 1 个木门。
        s.inv.inv.set(0, None);
        game.frame_with(&FrameInput::default(), 0.2, &mut s);
        let before = door_count(&game, s.inv);
        let mine = FrameInput {
            attack_held: true,
            ..FrameInput::default()
        };
        for _ in 0..250 {
            game.frame_with(&mine, 0.01, &mut s);
            if game.block(upper_pos) == Some(AIR) {
                break;
            }
        }
        assert_eq!(
            (game.block(door_pos), game.block(upper_pos)),
            (Some(AIR), Some(AIR))
        );
        assert_eq!(door_count(&game, s.inv) - before, 1);

        // 复原打开的门并保存，验证重开存档后两半仍保持打开。
        game.set_block(door_pos, ids.lower_open);
        game.set_block(upper_pos, ids.upper_open);
        game.save().unwrap();
        (door_pos, ids)
    };

    let mut reopened = VoxelGame::open_with_packs(
        &Default::default(),
        Some(dir.clone()),
        999,
        cfg(),
        Default::default(),
        PackConfig::sandbox_only(),
    )
    .unwrap();
    step_frames(&mut reopened, 300);
    assert_eq!(reopened.block(door_pos), Some(ids.lower_open));
    assert_eq!(
        reopened.block(door_pos.offset([0, 1, 0])),
        Some(ids.upper_open)
    );

    // 挖掉支撑块后，上下两半都应被清除。
    reopened.set_block(door_pos.offset([0, -1, 0]), AIR);
    step_frames(&mut reopened, 60);
    assert_eq!(reopened.block(door_pos), Some(AIR));
    assert_eq!(reopened.block(door_pos.offset([0, 1, 0])), Some(AIR));
    let _ = std::fs::remove_dir_all(&dir);
}
