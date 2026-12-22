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
