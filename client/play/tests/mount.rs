//! 坐骑：给野生奶畜上鞍、骑着走上一格高的台阶、下来、取下鞍。
#![cfg(feature = "husbandry")]

use glam::Vec3;
use mw_items::{ItemStack, PlayerInv};
use mw_play::{
    default_items,
    vehicles::{MOUNT_HOST_KIND, MOUNT_KIND},
    Mode, Survival, VoxelGame,
};
use mw_player::{FrameInput, MoveInput};
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry};

fn frames(game: &mut VoxelGame, s: &mut Survival, input: FrameInput, n: u32) {
    for _ in 0..n {
        game.frame_with(&input, 0.05, s);
    }
}

fn aim(game: &mut VoxelGame, at: Vec3) {
    let to = at - game.player().camera().eye.as_vec3();
    game.player_mut().look.yaw = to.x.atan2(-to.z);
    game.player_mut().look.pitch = to.y.atan2(to.x.hypot(to.z));
}

#[test]
fn saddle_ride_up_a_step_and_take_the_saddle_back() {
    let (items, _) = default_items().unwrap();
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::open(None, 2026, cfg).unwrap();
    let saddle = items.id("saddle").expect("鞍在物品表里");
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    inv.inv.set(0, Some(ItemStack::new(saddle, 1)));
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    for _ in 0..300 {
        frames(&mut game, &mut s, FrameInput::default(), 1);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let feet = game.player().body.pos;
    let (cx, cy, cz) = (feet.x as i32, feet.y.floor() as i32, feet.z as i32);
    let stone = game.registry().lookup("base:stone").unwrap();
    for x in -3..=16 {
        for z in -3..=3 {
            game.set_block(BlockPos::new(cx + x, cy - 1, cz + z), stone);
            for y in 0..5 {
                game.set_block(BlockPos::new(cx + x, cy + y, cz + z), mw_world::AIR);
            }
        }
    }
    // 东边七格起地面高一格。
    for x in 7..=16 {
        for z in -3..=3 {
            game.set_block(BlockPos::new(cx + x, cy, cz + z), stone);
        }
    }
    game.player_mut()
        .teleport(Vec3::new(cx as f32 + 0.5, cy as f32, cz as f32 + 0.5));
    let spot = Vec3::new(cx as f32 + 2.5, cy as f32, cz as f32 + 0.5);
    let mm = spot.to_array().map(|v| (v * 1000.0) as i32);
    let animal = game
        .spawn_actor_kind(MOUNT_HOST_KIND, mm, None)
        .expect("畜牧包登记了奶畜");
    let aim_at = |game: &mut VoxelGame, id: u64| {
        let all = game.actor_instances(1.0);
        let at = Vec3::from(all.iter().find(|a| a.id == id).unwrap().pos);
        aim(game, at + Vec3::Y * 0.5);
    };
    aim_at(&mut game, animal);
    let click = FrameInput {
        use_pressed: true,
        ..FrameInput::default()
    };
    frames(&mut game, &mut s, click, 1);
    assert_eq!(s.inv.inv.get(0), None, "鞍装到牲畜身上了");
    let kinds = |game: &mut VoxelGame| game.actor_instances(1.0);
    assert!(kinds(&mut game).iter().all(|a| a.id != animal));
    let id = kinds(&mut game)
        .iter()
        .find(|a| a.kind_name == MOUNT_KIND)
        .expect("变成坐骑")
        .id;
    frames(&mut game, &mut s, FrameInput::default(), 20);
    aim_at(&mut game, id);
    frames(&mut game, &mut s, click, 1);
    assert_eq!(game.riding(), Some(id), "骑上了");

    let walk = FrameInput {
        movement: MoveInput {
            forward: 1.0,
            ..MoveInput::default()
        },
        ..FrameInput::default()
    };
    frames(&mut game, &mut s, walk, 30);
    let at = game.player().body.pos;
    assert!(at.x as f32 > cx as f32 + 8.0, "{at}");
    assert!(
        (at.y as f32 - (cy as f32 + 2.1)).abs() < 0.05,
        "骑着上了台阶 {at}"
    );

    let sneak = FrameInput {
        movement: MoveInput {
            sneak: true,
            ..MoveInput::default()
        },
        ..FrameInput::default()
    };
    frames(&mut game, &mut s, sneak, 1);
    assert_eq!(game.riding(), None);
    frames(&mut game, &mut s, FrameInput::default(), 20);
    aim_at(&mut game, id);
    let hit = FrameInput {
        attack_held: true,
        ..FrameInput::default()
    };
    frames(&mut game, &mut s, hit, 1);
    assert!(kinds(&mut game).iter().all(|a| a.id != id));
    assert!(kinds(&mut game)
        .iter()
        .any(|a| a.kind_name == MOUNT_HOST_KIND));
    assert!((0..s.inv.inv.len()).any(|i| s.inv.inv.get(i).is_some_and(|x| x.item == saddle)));
}
