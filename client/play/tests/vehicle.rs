//! 单机里的载具：右键核心出发、开走、下车站在甲板上、挖放、存档再开、停车放回世界。
use glam::Vec3;
use mw_items::{ItemStack, PlayerInv};
use mw_play::{default_items, Mode, Survival, VoxelGame};
use mw_player::{FrameInput, MoveInput};
use mw_stream::StreamConfig;
use mw_world::{BlockId, BlockPos, BlockRegistry, AIR};
use std::path::Path;

const DT: f32 = 1.0 / 60.0;
/// 场地在高空，周围没有别的方块。
const FLOOR: i32 = 180;

fn open(dir: &Path) -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 3,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    VoxelGame::open(Some(dir.to_path_buf()), 2026, cfg).unwrap()
}

fn run(game: &mut VoxelGame, s: &mut Survival, input: &FrameInput, frames: u32) {
    for _ in 0..frames {
        for note in game.frame_with(input, DT, s).notices {
            println!("{note}");
        }
    }
}

fn load(game: &mut VoxelGame, s: &mut Survival) {
    for _ in 0..500 {
        run(game, s, &FrameInput::default(), 1);
        let around = [-30, 0, 30];
        let ready = |x: i32, z: i32| game.block(BlockPos::new(x, FLOOR, z)).is_some();
        if around.iter().all(|&x| around.iter().all(|&z| ready(x, z))) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    panic!("区块没有载入");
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

fn click(sneak: bool) -> FrameInput {
    FrameInput {
        use_pressed: true,
        use_held: true,
        ..moving(0.0, sneak)
    }
}

/// 五乘五的木板车，四角有轮子，核心两边是发动机，副驾前方有挡块接住急刹滑行的站立乘员。
fn build(game: &mut VoxelGame, core: BlockPos) -> usize {
    let id = |n: &str| game.registry().lookup(n).unwrap();
    let [planks, stone, wheel, engine, middle] = [
        "base:planks",
        "base:stone",
        "base:vehicle_wheel",
        "base:vehicle_engine",
        "base:vehicle_core",
    ]
    .map(id);
    // 椅背朝南，车头朝北。
    let middle = game.registry().variant(middle, 2).unwrap();
    let mut count = 0;
    for x in -2i32..=2 {
        for z in -2i32..=2 {
            let block = match (x.abs(), z.abs()) {
                (0, 0) => middle,
                (1, 0) => engine,
                _ => planks,
            };
            game.set_block(core.offset([x, 0, z]), block);
            count += 1;
            if (x.abs(), z.abs()) == (2, 2) {
                game.set_block(core.offset([x, -1, z]), wheel);
                count += 1;
            }
        }
    }
    game.set_block(core.offset([1, 1, -2]), stone);
    count + 1
}

fn count(game: &VoxelGame) -> usize {
    let mut n = 0;
    for x in -40..40 {
        for z in -40..40 {
            for y in 1..8 {
                let b = game.block(BlockPos::new(x, FLOOR + y, z));
                n += usize::from(b.is_some_and(|b| b != AIR));
            }
        }
    }
    n
}

#[test]
fn launch_drive_walk_edit_save_and_park() {
    let dir = std::env::temp_dir().join(format!("mw-vehicle-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (items, _) = default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let plank = items.id("plank").expect("木板");
    inv.inv.set(0, Some(ItemStack::new(plank, 5)));
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let idle = FrameInput::default();
    let mut game = open(&dir);
    let stand = Vec3::new(0.5, FLOOR as f32 + 1.0, 0.5);
    game.player_mut().body.can_fly = true;
    game.player_mut().body.flying = true;
    game.player_mut().teleport(stand);
    load(&mut game, &mut s);
    let stone = game.registry().lookup("base:stone").unwrap();
    for x in -40..40 {
        for z in -40..40 {
            game.set_block(BlockPos::new(x, FLOOR, z), stone);
        }
    }
    let core = BlockPos::new(0, FLOOR + 2, 10);
    let blocks = build(&mut game, core);
    game.player_mut().body.flying = false;
    game.player_mut().body.can_fly = false;

    // 站在车尾甲板上，低头右键核心，车头朝看的方向（-z）。
    let deck = Vec3::new(0.5, FLOOR as f32 + 3.0, 12.5);
    game.player_mut().teleport(deck);
    game.player_mut().look.yaw = 0.0;
    game.player_mut().look.pitch = -0.6;
    run(&mut game, &mut s, &click(false), 1);
    let key = game.driving().expect("右键核心就坐上去");
    assert_eq!(count(&game), 0, "方块都离开了世界");
    let at = |g: &VoxelGame| g.vehicle_pose(key).unwrap().at;

    // 开一秒半，人跟着车走。
    run(&mut game, &mut s, &idle, 30);
    let from = at(&game);
    run(&mut game, &mut s, &moving(1.0, false), 90);
    let to = at(&game);
    assert!(to[2] < from[2] - 3.0, "{from:?} -> {to:?}");
    let feet = game.player().body.pos;
    assert!((feet.z - to[2] as f32 - 0.5).abs() < 0.2, "{feet} {to:?}");

    // 潜行下车，落在还在滑行的车上，跟着它停下来。
    run(&mut game, &mut s, &moving(0.0, true), 1);
    assert_eq!(game.driving(), None);
    run(&mut game, &mut s, &idle, 300);
    let (on, inner) = game.on_space().expect("站在甲板上");
    assert_eq!(on, key);
    assert!((inner.y - 1.0).abs() < 0.05, "{inner}");

    // 在车上低头放一块木板，再挖回来。
    let block = |g: &VoxelGame, p: BlockPos| g.space_block(key, p).unwrap();
    let planks: BlockId = game.registry().lookup("base:planks").unwrap();
    let cells = |g: &VoxelGame| {
        let all = (-3..=3).flat_map(|x| (-3..=3).map(move |z| BlockPos::new(x, 1, z)));
        all.filter(|p| block(g, *p) == planks).count()
    };
    game.player_mut().look.yaw += std::f32::consts::PI - 0.35;
    game.player_mut().look.pitch = -0.75;
    run(&mut game, &mut s, &click(false), 1);
    assert_eq!(cells(&game), 1, "放在甲板上");
    run(&mut game, &mut s, &idle, 5);
    // 站在甲板上对着车上的方块，信息卡照样有。
    let card = game
        .look_aimed(None, false, None)
        .expect("甲板上的方块有信息");
    assert_eq!(card.lines[0], "木板");
    let dig = FrameInput {
        attack_held: true,
        ..idle
    };
    for _ in 0..300 {
        run(&mut game, &mut s, &dig, 1);
        if cells(&game) == 0 {
            break;
        }
    }
    assert_eq!(cells(&game), 0);

    // 下了车站在旁边的地上平视车身，也有信息卡。
    let stood_on = game.player().body.pos;
    let beside = at(&game);
    game.player_mut()
        .teleport(Vec3::new(5.0, beside[1] as f32 - 1.62, beside[2] as f32));
    game.player_mut().look.yaw = -std::f32::consts::FRAC_PI_2;
    game.player_mut().look.pitch = 0.0;
    let out = game.frame_with(&idle, DT, &mut s);
    let card = game
        .look_aimed(out.target, false, None)
        .expect("车外看车身");
    assert!(card.lines[1].starts_with("base:"), "{:?}", card.lines);
    game.player_mut().teleport(stood_on);
    run(&mut game, &mut s, &idle, 30);

    // 存档再开，车还在原处，格子没少。
    run(&mut game, &mut s, &idle, 30);
    let rest = at(&game);
    let stood = game.player().body.pos;
    game.save().unwrap();
    drop(game);
    let mut game = open(&dir);
    game.player_mut().teleport(stood);
    game.player_mut().body.can_fly = true;
    game.player_mut().body.flying = true;
    load(&mut game, &mut s);
    game.player_mut().body.flying = false;
    game.player_mut().body.can_fly = false;
    run(&mut game, &mut s, &idle, 60);
    assert_eq!(game.vehicles(), [key]);
    let again = at(&game);
    for i in 0..3 {
        assert!((again[i] - rest[i]).abs() < 0.05, "{rest:?} {again:?}");
    }

    // 站在旁边的地上也能拆：挖下车边的木板，再补回去。
    let pose = game.vehicle_pose(key).unwrap();
    let out = |p: [f64; 3]| Vec3::from(pose.point_out(p).map(|v| v as f32));
    let beside = out([5.0, 0.0, 0.5]);
    let ground = FLOOR as f32 + 1.0;
    game.player_mut()
        .teleport(Vec3::new(beside.x, ground, beside.z));
    run(&mut game, &mut s, &idle, 30);
    assert!(game.on_space().is_none());
    let face = |g: &mut VoxelGame, p: [f64; 3]| {
        let way = (out(p) - g.player().camera().eye).normalize();
        let look = &mut g.player_mut().look;
        (look.yaw, look.pitch) = (way.x.atan2(-way.z), way.y.asin());
    };
    let edge = BlockPos::new(2, 0, 0);
    assert_eq!(block(&game, edge), planks);
    face(&mut game, [2.95, 0.6, 0.5]);
    run(&mut game, &mut s, &idle, 1);
    assert_eq!(game.space_aim().map(|a| a.cell), Some([2, 0, 0]));
    for _ in 0..300 {
        run(&mut game, &mut s, &dig, 1);
        if block(&game, edge) == AIR {
            break;
        }
    }
    assert_eq!(block(&game, edge), AIR, "站在地上挖不动");
    face(&mut game, [1.95, 0.6, 0.5]);
    run(&mut game, &mut s, &idle, 1);
    run(&mut game, &mut s, &click(false), 1);
    assert_eq!(block(&game, edge), planks, "站在地上放不上");
    run(&mut game, &mut s, &idle, 60);

    // 停稳后放回世界，一格不少，人没有卡在方块里。
    game.park_vehicle(key).unwrap();
    assert!(game.vehicles().is_empty());
    run(&mut game, &mut s, &idle, 60);
    assert_eq!(count(&game), blocks);
    assert!(game.on_space().is_none());
    assert!(game.player().body.pos.y >= FLOOR as f32 + 1.0);
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}
