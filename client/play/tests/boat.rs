use glam::{Vec2, Vec3};
use mw_items::{ItemStack, PlayerInv};
use mw_play::{default_items, vehicles::BOAT_KIND, Mode, Survival, VoxelGame};
use mw_player::{FrameInput, MoveInput};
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

fn frames(game: &mut VoxelGame, s: &mut Survival, input: FrameInput, n: u32) {
    for _ in 0..n {
        game.frame_with(&input, 0.016, s);
    }
}

fn moving(forward: f32, sneak: bool) -> FrameInput {
    FrameInput {
        movement: MoveInput {
            forward,
            sneak,
            ..MoveInput::default()
        },
        ..FrameInput::default()
    }
}

#[test]
fn place_board_row_leave_and_take_back() {
    let (items, _) = default_items().unwrap();
    let mut game = VoxelGame::open(None, 2026, cfg()).unwrap();
    let boat = items.id("boat").expect("船在物品表里");
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    inv.inv.set(0, Some(ItemStack::new(boat, 1)));
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    for _ in 0..300 {
        frames(&mut game, &mut s, FrameInput::default(), 1);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    // 在出生点上空挖一片开阔的水面，玩家站在上面的石台上。
    let feet = game.player().body.pos;
    let (cx, cy, cz) = (feet.x as i32, feet.y.floor() as i32, feet.z as i32);
    let water = game.registry().lookup("base:water").unwrap();
    let stone = game.registry().lookup("base:stone").unwrap();
    for x in -14..=14 {
        for z in -14..=14 {
            game.set_block(BlockPos::new(cx + x, cy - 2, cz + z), stone);
            game.set_block(BlockPos::new(cx + x, cy - 1, cz + z), water);
            for y in 0..4 {
                game.set_block(BlockPos::new(cx + x, cy + y, cz + z), mw_world::AIR);
            }
        }
    }
    let stand = Vec3::new(cx as f32 + 0.5, cy as f32, cz as f32 + 0.5);
    game.set_block(BlockPos::new(cx, cy - 1, cz), stone);
    game.player_mut().teleport(stand);

    // 向北俯视水面放船。
    let look = FrameInput {
        mouse_delta: Vec2::new(0.0, 260.0),
        ..FrameInput::default()
    };
    frames(&mut game, &mut s, look, 1);
    let click = FrameInput {
        use_pressed: true,
        ..FrameInput::default()
    };
    frames(&mut game, &mut s, click, 1);
    assert_eq!(s.inv.inv.get(0), None, "船从背包里拿出去了");
    let placed = game.actor_instances(1.0);
    let b = placed
        .iter()
        .find(|a| a.kind_name == BOAT_KIND)
        .expect("水面上有船")
        .clone();

    // 准星对着船右键上船。
    frames(&mut game, &mut s, FrameInput::default(), 60);
    let eye = game.player().camera().eye;
    let to = Vec3::from(b.pos) + Vec3::Y * 0.2 - eye;
    game.player_mut().look.yaw = to.x.atan2(-to.z);
    game.player_mut().look.pitch = to.y.atan2(to.x.hypot(to.z));
    frames(&mut game, &mut s, click, 1);
    assert_eq!(game.riding(), Some(b.id), "上船了");

    // 划两秒：人和船一起走。
    game.player_mut().look.yaw = 0.0;
    let start = game.player().body.pos;
    frames(&mut game, &mut s, moving(1.0, false), 120);
    let now = game.player().body.pos;
    assert!(start.distance(now) > 5.0, "{start} -> {now}");
    let actor = game.actor_instances(1.0);
    let at = Vec3::from(actor.iter().find(|a| a.id == b.id).unwrap().pos);
    assert!(at.distance(now) < 0.5, "人在船上 {at} {now}");

    // 按潜行下船，船留在原地。
    frames(&mut game, &mut s, moving(0.0, true), 1);
    assert_eq!(game.riding(), None);
    frames(&mut game, &mut s, FrameInput::default(), 30);

    // 左键收回背包。
    let at = game.actor_instances(1.0);
    let at = Vec3::from(at.iter().find(|a| a.id == b.id).unwrap().pos);
    let eye = game.player().camera().eye;
    let to = at + Vec3::Y * 0.2 - eye;
    game.player_mut().look.yaw = to.x.atan2(-to.z);
    game.player_mut().look.pitch = to.y.atan2(to.x.hypot(to.z));
    let hit = FrameInput {
        attack_held: true,
        ..FrameInput::default()
    };
    frames(&mut game, &mut s, hit, 1);
    assert!(game.actor_instances(1.0).iter().all(|a| a.id != b.id));
    assert!((0..s.inv.inv.len()).any(|i| s.inv.inv.get(i).is_some_and(|x| x.item == boat)));
}
