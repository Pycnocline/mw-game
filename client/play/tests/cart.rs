//! 矿车：放到铁轨上、上车、推到头、下车、收回。

use glam::Vec3;
use mw_items::{ItemStack, PlayerInv};
use mw_play::{default_items, vehicles::CART_KIND, Mode, Survival, VoxelGame};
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
fn place_ride_to_the_end_of_the_track_and_take_back() {
    let (items, _) = default_items().unwrap();
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::open(None, 2026, cfg).unwrap();
    let cart = items.id("cart").expect("矿车在物品表里");
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    inv.inv.set(0, Some(ItemStack::new(cart, 1)));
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
    let rail = game.registry().lookup("base:rail").unwrap();
    for x in -3..=12 {
        for z in -3..=3 {
            game.set_block(BlockPos::new(cx + x, cy - 1, cz + z), stone);
            for y in 0..4 {
                game.set_block(BlockPos::new(cx + x, cy + y, cz + z), mw_world::AIR);
            }
        }
    }
    // 玩家脚边向东一条十格长的直轨。
    for x in 1..=10 {
        game.set_block(BlockPos::new(cx + x, cy, cz), rail);
    }
    game.player_mut()
        .teleport(Vec3::new(cx as f32 + 0.5, cy as f32, cz as f32 + 0.5));
    let spot = Vec3::new(cx as f32 + 2.5, cy as f32 + 0.1, cz as f32 + 0.5);
    aim(&mut game, spot);
    let click = FrameInput {
        use_pressed: true,
        ..FrameInput::default()
    };
    frames(&mut game, &mut s, click, 1);
    assert_eq!(s.inv.inv.get(0), None, "矿车从背包里拿出去了");
    let id = game
        .actor_instances(1.0)
        .iter()
        .find(|a| a.kind_name == CART_KIND)
        .expect("铁轨上有矿车")
        .id;
    frames(&mut game, &mut s, FrameInput::default(), 20);
    aim(&mut game, spot + Vec3::Y * 0.3);
    frames(&mut game, &mut s, click, 1);
    assert_eq!(game.riding(), Some(id), "上车了");

    let push = FrameInput {
        movement: MoveInput {
            forward: 1.0,
            ..MoveInput::default()
        },
        ..FrameInput::default()
    };
    frames(&mut game, &mut s, push, 120);
    let at = game.player().body.pos;
    // 车朝上车前的视线方向（东）走到轨道尽头，不会掉出去。
    assert!((at.x as f32 - (cx as f32 + 11.0)).abs() < 0.01, "{at}");
    assert!((at.z as f32 - (cz as f32 + 0.5)).abs() < 0.01, "{at}");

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
    let actor = game.actor_instances(1.0);
    let pos = Vec3::from(actor.iter().find(|a| a.id == id).unwrap().pos);
    aim(&mut game, pos + Vec3::Y * 0.3);
    let hit = FrameInput {
        attack_held: true,
        ..FrameInput::default()
    };
    frames(&mut game, &mut s, hit, 1);
    assert!(game.actor_instances(1.0).iter().all(|a| a.id != id));
    assert!((0..s.inv.inv.len()).any(|i| s.inv.inv.get(i).is_some_and(|x| x.item == cart)));
}
