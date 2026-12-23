//! /setblock 与 /seed 的叠加界面测试：权限、反馈文字和剪贴板。

use super::tests::{rig, say};
use mw_player::FrameInput;
use std::time::{Duration, Instant};

fn load_around_player(g: &mut mw_play::VoxelGame) {
    let deadline = Instant::now() + Duration::from_secs(60);
    let p = g.player().body.pos;
    let above = mw_world::BlockPos::new(p.x as i32, p.y as i32 + 6, p.z as i32);
    while Instant::now() < deadline && g.block(above).is_none() {
        g.frame(&FrameInput::default(), 1. / 60.);
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn setblock_needs_cheats_then_places_relative_to_the_player() {
    let (mut o, mut g, mut u) = rig();
    assert!(say(&mut o, &mut g, &mut u, "/setblock ~ ~6 ~ stone").contains("/cheats on"));
    say(&mut o, &mut g, &mut u, "/cheats on");
    load_around_player(&mut g);
    let reply = say(&mut o, &mut g, &mut u, "/setblock ~ ~6 ~ stone");
    assert!(reply.contains("已在") && reply.contains("stone"), "{reply}");
    let p = g.player().body.pos;
    let at = mw_world::BlockPos::new(
        p.x.floor() as i32,
        p.y.floor() as i32 + 6,
        p.z.floor() as i32,
    );
    assert_ne!(g.block(at), Some(mw_world::AIR));
    assert!(say(&mut o, &mut g, &mut u, "/setblock ~ ~6 ~ nonsense").contains("没有叫"));
}

#[test]
fn seed_reports_version_and_copies_the_number() {
    let (mut o, mut g, mut u) = rig();
    let reply = say(&mut o, &mut g, &mut u, "/seed");
    assert!(reply.contains('7'), "{reply}");
    assert!(reply.contains(&format!("生成器版本 {}", g.generator().0)));
    assert!(reply.contains("预设：standard"), "{reply}");
    assert_eq!(o.clipboard.as_deref(), Some("7"));
}

#[test]
fn remote_input_uses_the_chat_parser_without_local_echo_or_side_effects() {
    use super::{NetHudState, Press};
    use mw_chat::{Command, Submitted};
    use winit::keyboard::KeyCode;

    let (mut overlay, mut game, mut ui) = rig();
    overlay.net = Some(NetHudState::connecting());
    overlay.cheats = true;
    let before = game.player().body.pos;
    for line in ["你好", "/tp 7 8 9"] {
        overlay.chat.open(line);
        let Press::Used(Some(submitted)) = overlay.key(KeyCode::Enter, None, false, true) else {
            panic!("聊天输入应交给联机会话处理");
        };
        assert!(matches!(
            &submitted,
            Submitted::Say(_) | Submitted::Command(Command::Tp(_))
        ));
        assert!(overlay.take_swallow());
        // 即便误投给单机入口，也不能提前回显发言或在本地执行命令。
        overlay.submit(submitted, &mut game, &mut ui);
    }
    assert!(overlay.chat.log.is_empty());
    assert_eq!(game.player().body.pos, before);
    assert!(!game.teleporting());
}

#[test]
fn remote_claim_and_team_commands_are_queued_for_server_without_local_effects() {
    use super::{NetHudState, Press};
    use winit::keyboard::KeyCode;

    let (mut overlay, mut game, _ui) = rig();
    overlay.net = Some(NetHudState::connecting());
    let cases = [
        "/team north",
        "/team invite 2 member",
        "/claim -1 2",
        "/UNCLAIM",
    ];
    for line in cases {
        overlay.chat.open(line);
        let Press::Used(None) = overlay.key(KeyCode::Enter, None, false, true) else {
            panic!("领地命令应入联机队列：{line}");
        };
        assert!(!overlay.chat.is_open());
        assert!(overlay.take_swallow());
    }
    assert_eq!(overlay.take_remote_claims(), cases);
    assert!(overlay.take_remote_claims().is_empty());
    assert!(overlay.chat.log.is_empty());
    // 不能落入单机领地执行队列。
    overlay.run_pending_claims(&mut game);
    assert!(overlay.chat.log.is_empty());
}

#[test]
fn give_takes_standard_names_in_any_case_and_suggests_on_typos() {
    let (mut o, mut g, mut u) = rig();
    say(&mut o, &mut g, &mut u, "/cheats on");
    for line in ["/give base:tnt 2", "/give Base:TNT", "/give 炸药"] {
        let reply = say(&mut o, &mut g, &mut u, line);
        assert!(reply.contains("炸药"), "{line}: {reply}");
    }
    let tnt = u.items().id("tnt").unwrap();
    assert_eq!(u.find_item("tnt"), Ok(tnt));
    let reply = say(&mut o, &mut g, &mut u, "/give base:tnnt");
    assert!(reply.contains("base:tnt"), "{reply}");
}

#[test]
fn tp_and_waypoints_reject_out_of_bounds_nan_inf_and_overflow() {
    let (mut o, mut g, mut u) = rig();
    say(&mut o, &mut g, &mut u, "/cheats on");
    let before = g.player().body.pos;
    for bad in [
        "/tp 1e30 64 0",
        "/tp nan 64 0",
        "/tp inf 64 0",
        "/tp -inf 64 0",
        "/tp 1e309 64 0",
        "/tp -2147483648 64 0",
        "/tp 2147483647 64 0",
    ] {
        let reply = say(&mut o, &mut g, &mut u, bad);
        assert!(
            !reply.contains("已传送") && !reply.to_ascii_lowercase().contains("teleported"),
            "{bad} 不应成功传送：{reply}"
        );
        assert_eq!(g.player().body.pos, before, "{bad} 不应移动玩家");
        assert!(!g.teleporting(), "{bad} 不应进入等待态");
    }

    // 越界 / 非有限位置下添加路标应被拒绝。
    for bad_pos in [
        glam::Vec3::new(1e30, 64.0, 0.0),
        glam::Vec3::new(f32::NAN, 64.0, 0.0),
        glam::Vec3::new(f32::INFINITY, 64.0, 0.0),
    ] {
        g.player_mut().body.pos = bad_pos.as_dvec3();
        let reply = say(&mut o, &mut g, &mut u, "/waypoint add badwp");
        assert!(
            reply.contains(&mw_world::HORIZONTAL_LIMIT.to_string()),
            "越界添加路标应报错：{reply}"
        );
        assert!(o.waypoints.find("badwp").is_none());
    }
    g.player_mut().body.pos = before;

    // 传送到已存在的越界路标也应被拒绝（此时尚未有合法传送挂起）。
    o.waypoints.add("edge_oob", [i32::MAX, 64, 0]).unwrap();
    let wp_reply = say(&mut o, &mut g, &mut u, "/tp edge_oob");
    assert!(
        wp_reply.contains(&mw_world::HORIZONTAL_LIMIT.to_string()),
        "传送到越界路标应报错：{wp_reply}"
    );
    assert!(!g.teleporting());

    // /setblock 极大值应报错而不静默截断。
    let sb = say(&mut o, &mut g, &mut u, "/setblock 1e30 64 0 stone");
    assert!(sb.contains("超出"), "{sb}");

    // 旧 3000 万限制以上但在统一水平上限内应当允许。
    let ok_far = say(&mut o, &mut g, &mut u, "/tp 40000000 64 0");
    assert!(ok_far.contains("已传送"), "{ok_far}");
    assert!(g.teleporting());
}
