#![cfg(feature = "factory")]
//! 熔星炉整机：成形后外环自动能走；从平台沿楼梯塔上桥、踏上环、绕炉心一圈、再回到桥上；
//! 存档重开环还在，拆掉控制器、人也离开后环就收走。
mod afar;
mod jump;

use glam::{Vec2, Vec3};
use mw_play::{PackConfig, VoxelGame, WorldProfile};
use mw_player::{FrameInput, MoveInput};
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, AIR};
use mw_worldgen::{FLAT_PRESET, FLAT_SURFACE};
use std::path::Path;
use std::time::{Duration, Instant};

const DT: f32 = 1.0 / 60.0;
/// 控制器。炉心在它北边 50 格，平台底面贴着地面。
const AT: BlockPos = BlockPos::new(8, FLAT_SURFACE as i32 + 2, 58);

fn open(dir: &Path) -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 8,
        radius_v: 13,
        threads: 4,
        ..StreamConfig::default()
    };
    VoxelGame::open_with_preset(
        &Models::default(),
        Some(dir.to_path_buf()),
        5,
        cfg,
        WorldProfile::stable(),
        PackConfig::default(),
        FLAT_PRESET,
    )
    .unwrap()
}

/// 一直推进到 `done`，最多等两分钟。
fn wait(game: &mut VoxelGame, what: &str, mut done: impl FnMut(&mut VoxelGame) -> bool) {
    let end = Instant::now() + Duration::from_secs(300);
    while !done(game) {
        assert!(Instant::now() < end, "等不到：{what}");
        game.frame(&FrameInput::default(), DT);
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// 造型脚本里的水平坐标换到世界。脚本以炉心正下方为原点，格子中心是整数。
fn spot(x: f32, z: f32) -> Vec2 {
    Vec2::new(AT.x as f32 + 0.5 + x, AT.z as f32 + 0.5 - 50.0 + z)
}

fn forward(jump: bool) -> FrameInput {
    FrameInput {
        movement: MoveInput {
            forward: 1.0,
            jump,
            ..MoveInput::default()
        },
        ..FrameInput::default()
    }
}

/// 朝主世界里的一点走，到了返回真。
fn walk_to(game: &mut VoxelGame, to: Vec2, frames: u32) -> bool {
    for _ in 0..frames {
        let p = game.player().body.pos.as_vec3();
        let way = to - Vec2::new(p.x, p.z);
        if way.length() < 0.3 {
            return true;
        }
        game.player_mut().look.yaw = way.x.atan2(-way.y);
        game.player_mut().look.pitch = 0.0;
        game.frame(&forward(false), DT);
    }
    false
}

/// 在环上朝格子坐标的 `way` 方向走一帧。外面看不到格子里的视角，按上一帧实际走的方向纠偏。
fn steer(game: &mut VoxelGame, way: Vec2) {
    let Some((_, from)) = game.on_space() else {
        return;
    };
    game.frame(&forward(false), DT);
    let Some((_, to)) = game.on_space() else {
        return;
    };
    let gone = Vec2::new((to.x - from.x) as f32, (to.z - from.z) as f32);
    if (0.02..1.0).contains(&gone.length()) {
        // 视角角度加大时，从 -z 转向 +x。
        let turn = way.x.atan2(-way.y) - gone.x.atan2(-gone.y);
        let turn = turn.sin().atan2(turn.cos());
        game.player_mut().look.yaw += turn * 0.4;
    }
}

#[test]
fn walk_from_the_platform_onto_the_ring_and_all_the_way_round() {
    let dir = std::env::temp_dir().join(format!("mw-forge-ring-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut game = open(&dir);
    let far = [-90, 90].map(|d| BlockPos::new(AT.x + d, AT.y + 190, AT.z - 50));
    wait(&mut game, "周围区块", |g| {
        far.iter().chain([&AT]).all(|&p| g.block(p).is_some())
    });
    let controller = game.registry().lookup("base:star_forge_core_controller");
    game.set_block(AT, controller.unwrap()).unwrap();
    game.frame(&FrameInput::default(), DT);
    assert!(game.megabuild_start(AT) > 100_000);
    assert!(game.ring_landing().is_none(), "没成形不该有环");
    wait(&mut game, "搭完", |g| {
        g.megabuild_tick();
        g.megabuild_remaining() == 0
    });
    wait(&mut game, "成形后出现环", |g| {
        g.ring_landing().is_some()
    });

    // 平台上起步，一级级走上去，不用跳。
    let floor = AT.y as f32;
    let start = spot(-4.5, 36.0);
    game.teleport(Vec3::new(start.x, floor, start.y));
    wait(&mut game, "站稳", |g| {
        !g.teleporting() && g.player().body.on_ground
    });
    let corners = [(-4.5, 30.5), (3.5, 30.5), (3.5, 22.5), (-4.5, 22.5)];
    for turn in 0..=14 {
        let (x, z) = corners[turn % 4];
        let here = game.player().body.pos;
        assert!(
            walk_to(&mut game, spot(x, z), 400),
            "第 {turn} 段卡在 {here}"
        );
        let up = game.player().body.pos.y as f32 - floor;
        assert!((up - 3.0 * turn as f32).abs() < 0.1, "第 {turn} 段高 {up}");
        assert!(game.on_space().is_none(), "楼梯上不该被环吸走");
    }
    // 在塔顶跳一下也不会被吸走。
    game.frame(&forward(true), DT);
    for _ in 0..60 {
        game.frame(&FrameInput::default(), DT);
        assert!(game.on_space().is_none());
    }
    assert!(walk_to(&mut game, spot(0.0, 20.0), 400));
    assert!(walk_to(&mut game, spot(0.0, 13.2), 400));
    assert!(game.on_space().is_none());

    // 往前踏一步就在环上。
    for _ in 0..60 {
        if game.on_space().is_some() {
            break;
        }
        let to = spot(0.0, 5.0);
        walk_to(&mut game, to, 1);
    }
    let (_, feet) = game.on_space().expect("应踏上环");
    for _ in 0..30 {
        game.frame(&FrameInput::default(), DT);
    }
    assert!(game.player().body.on_ground, "{feet}");

    // 转身跑向并跳回桥上，站稳时已经不在环上；再踏上环。
    for i in 0..240 {
        let p = game.player().body.pos.as_vec3();
        let way = spot(0.0, 18.0) - Vec2::new(p.x, p.z);
        game.player_mut().look.yaw = way.x.atan2(-way.y);
        let jump = game.on_space().is_some() && i >= 12 && i % 24 < 3;
        game.frame(&forward(jump), DT);
        if game.on_space().is_none() && game.player().body.on_ground {
            break;
        }
    }
    let p = game.player().body.pos.as_vec3();
    assert!(game.on_space().is_none(), "没跳回桥上：{p}");
    assert!((41.4..42.6).contains(&(p.y - floor)), "没站在桥面上：{p}");
    for _ in 0..240 {
        walk_to(&mut game, spot(0.0, 5.0), 1);
        if game.on_space().is_some() && game.player().body.on_ground {
            break;
        }
    }
    let (key, feet) = game.on_space().expect("应再踏上环");

    // 沿圆边走到护栏的口，再到步道上跑一整圈。格子坐标 x 沿圈，z 沿截面。
    let on = |g: &VoxelGame| g.on_space().map(|(_, p)| p.as_vec3());
    let gate = ((feet.x as f32 - 24.0) / 32.0).round() * 32.0 + 24.0;
    for _ in 0..900 {
        let p = on(&game).expect("沿圆边走不该掉下去");
        if (gate - p.x).abs() < 0.3 {
            break;
        }
        steer(&mut game, Vec2::new(gate - p.x, 0.0));
    }
    for _ in 0..300 {
        let p = on(&game).unwrap();
        if (p.z - 10.5).abs() < 0.3 {
            break;
        }
        steer(&mut game, Vec2::new(0.0, 10.5 - p.z));
    }
    let p = on(&game).unwrap();
    assert!(
        (p.z - 10.5).abs() < 0.3 && p.y.abs() < 0.1,
        "没走到步道：{p}"
    );
    let (mut gone, mut last, mut highest) = (0.0, p.x, 0.0f32);
    for _ in 0..9000 {
        let p = on(&game).expect("绕圈时不该掉下去");
        let step = (p.x - last + 240.0).rem_euclid(480.0) - 240.0;
        (gone, last) = (gone + step, p.x);
        let (eye, _) = game.space_camera().unwrap();
        highest = highest.max(eye[1] as f32 - floor);
        if gone >= 480.0 {
            break;
        }
        steer(&mut game, Vec2::new(1.0, (10.5 - p.z) * 0.2));
    }
    assert!(gone >= 480.0, "只走了 {gone} 格");
    assert!(highest > 175.0, "没有走到环顶：{highest}");

    // #2672：验证环顶外侧受主世界重力作用（起跳立即按重力减速并落回，不飘出 16 格）。
    // 先沿横路翻到外侧甲板（z = 50），走到环顶（u = 240）后按一次跳。
    let walk_to_local = |game: &mut VoxelGame, target: Vec2, max_frames: u32| {
        for _ in 0..max_frames {
            let p = on(game).expect("前往环顶途中不应脱离");
            let diff = target - Vec2::new(p.x, p.z);
            let wrap_dx = (diff.x + 240.0).rem_euclid(480.0) - 240.0;
            if wrap_dx.hypot(diff.y) < 0.4 {
                return;
            }
            steer(game, Vec2::new(wrap_dx, diff.y));
        }
        panic!("没走到目标局部坐标 {target:?}，当前 {:?}", on(game));
    };
    let cur = on(&game).unwrap();
    let cross_u = ((cur.x - 24.0) / 32.0).round() * 32.0 + 24.0;
    walk_to_local(&mut game, Vec2::new(cross_u, 10.5), 600);
    walk_to_local(&mut game, Vec2::new(cross_u, 50.5), 600);
    for _ in 0..8000 {
        let p = on(&game).expect("沿外侧前往环顶途中不应脱离");
        if game.space_view().is_some_and(|(_, up)| up.y > 0.95) {
            break;
        }
        steer(&mut game, Vec2::new(1.0, (50.5 - p.z) * 0.2));
    }
    jump::check_top_jump(&mut game, key);

    game.save().unwrap();
    drop(game);
    // 用存档的副本走远了看，不动原来的。
    let copy = dir.with_extension("afar");
    afar::copy_dir(&dir, &copy);
    let mut game = open(&copy);
    wait(&mut game, "副本载入", |g| {
        g.block(AT).is_some() && g.ring_landing().is_some()
    });
    afar::whole(&mut game);
    drop(game);
    let _ = std::fs::remove_dir_all(&copy);

    // 存档重开，环还在，不会多出一座。
    let mut game = open(&dir);
    wait(&mut game, "重开后载入", |g| g.block(AT).is_some());
    for _ in 0..60 {
        game.frame(&FrameInput::default(), DT);
    }
    assert_eq!(
        game.on_space().map(|(k, _)| k),
        Some(key),
        "重开后还站在环上"
    );
    assert_eq!(game.clear_rings(), 0, "熔星炉的环不归命令拆");
    game.set_block(AT, AIR).unwrap();
    for _ in 0..60 {
        game.frame(&FrameInput::default(), DT);
    }
    assert!(game.on_space().is_some(), "人还站着，环不能从脚下消失");
    let ground = spot(-4.5, 36.0);
    game.teleport(Vec3::new(ground.x, AT.y as f32, ground.y));
    wait(&mut game, "人走后收走环", |g| {
        g.ring_landing().is_none()
    });
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}
