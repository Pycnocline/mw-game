//! 第三人称：跟着大环转一整圈，自己的身体始终脚踩环面、头朝环心，镜头不钻进环里；人和手按环上的灯受光。
use glam::{Vec2, Vec3};
use mw_play::{RingPlan, VoxelGame};
use mw_player::{FrameInput, ViewMode};
use mw_scene::voxel::figure::{Pose, Style};
use mw_stream::StreamConfig;
use mw_world::BlockRegistry;

const DT: f32 = 1.0 / 60.0;
/// 内侧地面离环心多远。
const FLOOR: f32 = 70.394;
const CENTER: Vec3 = Vec3::new(0.5, 400.0, 0.5);

/// 环在竖直的 xy 平面里，离轴线多远。
fn out(p: Vec3) -> f32 {
    (p - CENTER).truncate().length()
}

#[test]
fn the_body_stands_on_the_ring_all_the_way_round() {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::open(None, 2026, cfg).unwrap();
    let block = |n: &str| game.registry().lookup(n).unwrap();
    let (dirt, rock) = (block("base:dirt"), block("base:stone"));
    let plan = RingPlan {
        center: CENTER.as_dvec3().to_array(),
        heading: 0.0,
        lap_seconds: 30.0,
        skin: [dirt, dirt, rock],
    };
    let key = game.spawn_legacy_ring(&plan).unwrap();
    game.set_ring_vacuum(key, true).unwrap();
    let idle = FrameInput::default();
    game.return_to_ring_entrance(key).unwrap();

    let (mut on, mut lowest, mut highest) = (0, f32::MAX, f32::MIN);
    let mut last: Option<(Vec3, glam::Quat)> = None;
    for i in 0..2400 {
        // 上环以后抬头，镜头就要往地面那边退。
        let look = if i == 600 { -300.0 } else { 0.0 };
        let input = FrameInput {
            mouse_delta: Vec2::new(0.0, look),
            ..idle
        };
        let shown = game.frame(&input, DT);
        let me = game.stance();
        let here = me.feet.as_vec3();
        let whole = me.turn * glam::Quat::from_rotation_y(-me.yaw);
        if let Some((feet, was)) = last {
            assert!(was.angle_between(whole) < 0.4, "第 {i} 帧身体突然转向");
            assert!(on == 0 || feet.distance(here) < 0.5, "第 {i} 帧身体跳开");
        }
        last = Some((here, whole));
        if game.on_space().is_none() || !game.player().body.on_ground {
            assert_eq!(on, 0, "第 {i} 帧离开了环");
            continue;
        }
        on += 1;
        if on < 120 {
            continue;
        }
        let inward = ((CENTER - here) * Vec3::new(1.0, 1.0, 0.0)).normalize();
        assert!((me.turn * Vec3::Y).dot(inward) > 0.999, "头没有朝环心");
        assert!((out(here) - FLOOR).abs() < 0.05, "脚离地 {}", out(here));
        lowest = lowest.min(here.y);
        highest = highest.max(here.y);

        let (ahead, _) = game.space_view().unwrap();
        for mode in [ViewMode::Back, ViewMode::Front] {
            let (at, _) = game.render_view(mode, shown.camera.eye, ahead);
            assert!(
                out(at.as_vec3()) < FLOOR - 0.1,
                "第 {i} 帧镜头钻进环里：{}",
                out(at.as_vec3())
            );
            let far = at.distance(shown.camera.eye);
            let down = (at - shown.camera.eye).dot(inward.as_dvec3()) < -0.5;
            assert!(far > if down { 1.0 } else { 3.9 }, "镜头贴得太近：{far}");
        }
    }
    assert!(on > 1900, "站在环上 {on} 帧");
    assert!(lowest < CENTER.y - 69.0 && highest > CENTER.y + 69.0);
}

/// 环上的灯不在主世界里，站在上面的人仍要被照亮，离开以后就不再受它影响。
#[test]
fn lamps_on_the_ring_light_whoever_stands_there() {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::open(None, 2026, cfg).unwrap();
    let block = |n: &str| game.registry().lookup(n).unwrap();
    let (lamp, rock) = (block("base:lantern"), block("base:stone"));
    assert!(game.registry().emission(lamp) > 10);
    let plan = RingPlan {
        center: CENTER.as_dvec3().to_array(),
        heading: 0.0,
        lap_seconds: 120.0,
        skin: [lamp, rock, rock],
    };
    let lamp_key = game.spawn_legacy_ring(&plan).unwrap();
    game.set_ring_vacuum(lamp_key, true).unwrap();
    game.player_mut().teleport(Vec3::new(0.5, 464.0, 0.5));
    let lit = |g: &VoxelGame| {
        let me = g.figure_draw(g.own_person(false), Pose::default(), Style::Smith);
        let head = me.person.feet + me.person.turn * Vec3::Y * 1.6;
        (me.block_light, g.hand_light_at(head)[1])
    };
    // 环的光照在后台算，等它好。
    let mut body = (0, 0.0);
    let start = std::time::Instant::now();
    while start.elapsed().as_secs() < 60 {
        game.frame(&FrameInput::default(), DT);
        let eye = game.player().camera().eye;
        game.space_draws(eye.as_vec3(), 200.0);
        body = lit(&game);
        if game.on_space().is_some() && body.0 > 0 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert!(game.on_space().is_some(), "没有站上环");
    assert!(body.0 > 150 && body.1 > 0.6, "环上的灯没照到人：{body:?}");

    game.player_mut().teleport(CENTER.as_dvec3());
    game.frame(&FrameInput::default(), DT);
    assert_eq!(lit(&game), (0, 0.0), "离环几十格还被它照着");
}
