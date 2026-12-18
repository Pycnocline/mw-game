use mw_chat::*;

fn cmd(s: &str) -> Command {
    parse(s).unwrap_or_else(|e| panic!("{s}: {e}"))
}

#[test]
fn parses_gamemode_and_aliases() {
    assert_eq!(
        cmd("/gamemode creative"),
        Command::Gamemode(GameMode::Creative)
    );
    assert_eq!(cmd("/gm s"), Command::Gamemode(GameMode::Survival));
    assert_eq!(cmd("gm 1"), Command::Gamemode(GameMode::Creative));
    assert!(parse("/gm").is_err());
    assert!(parse("/gm banana").is_err());
}

#[test]
fn parses_tp_with_relative_coordinates() {
    assert_eq!(
        cmd("/tp ~ ~10 -3.5"),
        Command::Tp(TpTarget::Coords([
            Coord::Rel(0.0),
            Coord::Rel(10.0),
            Coord::Abs(-3.5)
        ]))
    );
    assert_eq!(cmd("/tp spawn"), Command::Tp(TpTarget::Spawn));
    assert_eq!(cmd("/home"), Command::Tp(TpTarget::Home));
    assert_eq!(
        cmd("/tp My Base"),
        Command::Tp(TpTarget::Waypoint("My Base".into()))
    );
    assert!(parse("/tp 1 2").is_err());
    assert!(parse("/tp 1 2 nope").is_err());
    assert!(parse("/tp nan 0 0").is_err());
    assert_eq!(Coord::Rel(2.0).resolve(5.0), 7.0);
}

#[test]
fn parses_time_forms() {
    assert_eq!(
        cmd("/time set noon"),
        Command::Time(TimeOp::Set(TimeValue::NOON))
    );
    assert_eq!(
        cmd("/time night"),
        Command::Time(TimeOp::Set(TimeValue::NIGHT))
    );
    assert_eq!(
        cmd("/time set 14:30"),
        Command::Time(TimeOp::Set(TimeValue(14.5)))
    );
    assert_eq!(cmd("/time add 3"), Command::Time(TimeOp::Add(3.0)));
    assert_eq!(cmd("/time stop"), Command::Time(TimeOp::Freeze(true)));
    assert!(parse("/time set 25:00").is_err());
    assert!(parse("/time set 12:75").is_err());
}

#[test]
fn parses_give_fly_speed_and_others() {
    assert_eq!(
        cmd("/give iron_ingot 64"),
        Command::Give {
            item: "iron_ingot".into(),
            count: 64
        }
    );
    assert_eq!(
        cmd("/give stone"),
        Command::Give {
            item: "stone".into(),
            count: 1
        }
    );
    assert!(parse("/give stone 0").is_err());
    assert!(parse("/give stone 99999").is_err());
    assert_eq!(cmd("/fly"), Command::Fly(None));
    assert_eq!(cmd("/cheats on"), Command::Cheats(Some(true)));
    assert_eq!(cmd("/cheats"), Command::Cheats(None));
    assert_eq!(cmd("/fly off"), Command::Fly(Some(false)));
    assert_eq!(cmd("/speed 2.5"), Command::Speed(2.5));
    assert!(parse("/speed 50").is_err());
    assert_eq!(
        cmd("/wp add Iron Cave"),
        Command::Waypoint(WaypointOp::Add("Iron Cave".into()))
    );
    assert_eq!(cmd("/waypoint list"), Command::Waypoint(WaypointOp::List));
    assert!(parse("/waypoint add").is_err());
    assert_eq!(cmd("/me waves hello"), Command::Me("waves hello".into()));
    assert_eq!(cmd("/minimap off"), Command::Minimap(Some(false)));
    assert!(parse("/pos extra").is_err());
    assert!(parse("/nonsense").unwrap_err().contains("未知命令"));
}

#[test]
fn every_spec_parses_to_something_or_a_usage_error() {
    for s in SPECS {
        match parse(&format!("/{}", s.name)) {
            Ok(_) => {}
            Err(e) => assert!(e.contains("用法"), "{}: {e}", s.name),
        }
        for a in s.aliases {
            assert_eq!(
                parse(&format!("/{a}")).is_ok(),
                parse(&format!("/{}", s.name)).is_ok()
            );
        }
    }
}

#[test]
fn completion_suggests_commands_and_options() {
    assert_eq!(suggest("/gam"), vec!["/gamemode"]);
    assert!(suggest("/").len() >= SPECS.len());
    assert_eq!(suggest("/gamemode c"), vec!["/gamemode creative"]);
    assert_eq!(suggest("/time set ni"), vec!["/time set night"]);
    assert_eq!(suggest("/fly "), vec!["/fly off", "/fly on"]);
    assert!(suggest("hello").is_empty());
}

#[test]
fn typing_enter_and_history() {
    let mut c = Chat::default();
    c.text("ignored while closed");
    assert!(c.line.text().is_empty());
    c.open("/");
    c.text("gm c");
    assert_eq!(
        c.key(ChatKey::Enter),
        Some(Submitted::Command(Command::Gamemode(GameMode::Creative)))
    );
    assert!(!c.is_open());
    c.open("");
    c.text("hello");
    assert_eq!(c.key(ChatKey::Enter), Some(Submitted::Say("hello".into())));
    c.open("");
    c.key(ChatKey::Up);
    assert_eq!(c.line.text(), "hello");
    c.key(ChatKey::Up);
    assert_eq!(c.line.text(), "/gm c");
    c.key(ChatKey::Down);
    c.key(ChatKey::Down);
    assert_eq!(c.line.text(), "");
    c.text("/bad");
    assert!(matches!(c.key(ChatKey::Enter), Some(Submitted::Invalid(_))));
    c.open("");
    assert_eq!(c.key(ChatKey::Enter), None);
}

#[test]
fn tab_cycles_candidates_and_escape_closes() {
    let mut c = Chat::default();
    c.open("/t");
    c.key(ChatKey::Tab);
    assert_eq!(c.line.text(), "/time");
    c.key(ChatKey::Tab);
    assert_eq!(c.line.text(), "/tp");
    c.key(ChatKey::Tab);
    assert_eq!(c.line.text(), "/time");
    c.key(ChatKey::Escape);
    assert!(!c.is_open());
}

#[test]
fn input_editing_handles_cursor_and_wide_chars() {
    let mut l = InputLine::default();
    l.insert("你好ab\n");
    assert_eq!(l.text(), "你好ab");
    l.left();
    l.left();
    l.insert("X");
    assert_eq!(l.text(), "你好Xab");
    l.backspace();
    l.delete();
    assert_eq!(l.text(), "你好b");
    l.home();
    l.backspace();
    assert_eq!(l.text(), "你好b");
    l.end();
    assert_eq!(l.cursor(), 3);
}

#[test]
fn log_caps_fades_and_scrolls() {
    let mut log = ChatLog::new(5);
    for i in 0..8 {
        log.push(Kind::System, format!("m{i}"), i as f64);
    }
    assert_eq!(log.len(), 5);
    assert_eq!(log.recent(2, 0)[1].text, "m7");
    assert_eq!(log.recent(2, 1)[1].text, "m6");
    let fresh = log.fading(8.5, 3.0, 10);
    assert_eq!(fresh.len(), 2);
    log.push(Kind::System, "a\nb", 9.0);
    assert_eq!(log.recent(2, 0)[0].text, "a");
}
