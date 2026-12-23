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
    assert!(c.is_open());
    assert_eq!(c.line.text(), "/bad");
    c.key(ChatKey::Escape);
    c.open("");
    assert_eq!(c.key(ChatKey::Enter), None);
    assert!(!c.is_open());
}

#[test]
fn parses_self_selectors_and_rejects_other_selectors() {
    let rel = TpTarget::Coords([Coord::Rel(10.0), Coord::Rel(0.0), Coord::Rel(-5.0)]);
    assert_eq!(cmd("/tp @s ~10 ~ ~-5"), Command::Tp(rel));
    let abs = TpTarget::Coords([Coord::Abs(24.0), Coord::Abs(80.0), Coord::Abs(-12.0)]);
    assert_eq!(cmd("/teleport @s 24 80 -12"), Command::Tp(abs));
    assert_eq!(cmd("/tp @s spawn"), Command::Tp(TpTarget::Spawn));
    assert_eq!(cmd("/tp @s home"), Command::Tp(TpTarget::Home));
    assert_eq!(
        cmd("/tp @s My Base"),
        Command::Tp(TpTarget::Waypoint("My Base".into()))
    );
    assert_eq!(
        cmd("/give @s stone 8"),
        Command::Give {
            item: "stone".into(),
            count: 8
        }
    );
    assert_eq!(
        cmd("/give @s stone"),
        Command::Give {
            item: "stone".into(),
            count: 1
        }
    );
    let err = "目前仅支持 @s（本人）选择器";
    assert_eq!(parse("/tp @a 0 0 0").unwrap_err(), err);
    assert_eq!(parse("/teleport @p spawn").unwrap_err(), err);
    assert_eq!(parse("/give @a stone 8").unwrap_err(), err);
    assert!(parse("/tp @s").unwrap_err().contains("用法"));
    assert!(parse("/give @s").unwrap_err().contains("用法"));
    assert!(spec::find("tp").unwrap().usage.contains("[@s]"));
    assert!(spec::find("give").unwrap().usage.contains("[@s]"));
}

#[test]
fn invalid_command_preserves_trimmed_line_and_keeps_chat_open_for_retry() {
    let mut c = Chat::default();
    c.open("  /tp @a 1 2 3  ");
    assert_eq!(
        c.key(ChatKey::Enter),
        Some(Submitted::Invalid("目前仅支持 @s（本人）选择器".into()))
    );
    assert!(c.is_open());
    assert_eq!(c.line.text(), "/tp @a 1 2 3");
    assert_eq!(c.line.cursor(), c.line.text().chars().count());
    c.line.set("/tp @s 1 2 3");
    let expected = TpTarget::Coords([Coord::Abs(1.0), Coord::Abs(2.0), Coord::Abs(3.0)]);
    assert_eq!(
        c.key(ChatKey::Enter),
        Some(Submitted::Command(Command::Tp(expected)))
    );
    assert!(!c.is_open());
    assert!(c.line.text().is_empty());
}

#[test]
fn allowed_specs_and_suggest_for_filter_privileged_commands() {
    let non_priv: Vec<&str> = spec::allowed_specs(false).map(|s| s.name).collect();
    assert_eq!(spec::allowed_specs(true).count(), SPECS.len());
    assert_eq!(non_priv.len(), 14);
    let priv_cmds = "gamemode tp time weather give clear fly speed gravity kill heal spawnpoint";
    for name in priv_cmds.split_ascii_whitespace() {
        assert!(!non_priv.contains(&name), "{name} should be privileged");
    }
    let open_cmds =
        "help pos seed cheats map minimap waypoint dock me clearchat diet spawn home sethome";
    for name in open_cmds.split_ascii_whitespace() {
        assert!(non_priv.contains(&name), "{name} should be non-privileged");
    }
    assert!(spec::suggest_for("/g", false).is_empty());
    assert_eq!(
        spec::suggest_for("/g", true),
        vec!["/gamemode", "/give", "/gravity"]
    );
    assert!(spec::suggest_for("/help g", false).is_empty());
    assert_eq!(
        spec::suggest_for("/help g", true),
        vec!["/help gamemode", "/help give", "/help gravity"]
    );
    assert_eq!(spec::suggest_for("/tp ", false), vec!["/tp @s"]);
    assert_eq!(spec::suggest_for("/teleport @", true), vec!["/teleport @s"]);
    assert_eq!(spec::suggest_for("/give @", false), vec!["/give @s"]);
}

#[test]
fn tab_cycles_candidates_and_escape_closes() {
    let mut c = Chat::default();
    c.open("/t");
    for want in ["/time", "/tntspeed", "/tp", "/time"] {
        c.key(ChatKey::Tab);
        assert_eq!(c.line.text(), want);
    }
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

#[test]
fn ring_takes_nothing_go_or_clear() {
    use mw_chat::RingOp;
    let ring = |line: &str| mw_chat::parse(line);
    assert_eq!(ring("/ring"), Ok(mw_chat::Command::Ring(RingOp::Build)));
    assert_eq!(ring("/ring GO"), Ok(mw_chat::Command::Ring(RingOp::Go)));
    assert_eq!(
        ring("/ring clear"),
        Ok(mw_chat::Command::Ring(RingOp::Clear))
    );
    assert!(ring("/ring spin").is_err());
}
