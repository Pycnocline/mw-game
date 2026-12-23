//! 命令的权限标记：`Command::name` 必须落在 `SPECS` 里，特权以 `SPECS` 为准。
use mw_chat::{parse, spec::find, Command};

const LINES: &[(&str, bool)] = &[
    ("/help", false),
    ("/gamemode creative", true),
    ("/tp 1 2 3", true),
    ("/tp spawn", false),
    ("/tp home", false),
    ("/spawn", false),
    ("/home", false),
    ("/sethome", false),
    ("/time set day", true),
    ("/weather rain", true),
    ("/give stone", true),
    ("/clear", true),
    ("/fly", true),
    ("/speed 2", true),
    ("/gravity 32", true),
    ("/pos", false),
    ("/seed", false),
    ("/cheats on", false),
    ("/map", false),
    ("/minimap", false),
    ("/waypoint list", false),
    ("/me hi", false),
    ("/clearchat", false),
    ("/kill", true),
    ("/heal", true),
    ("/spawnpoint", true),
    ("/diet", false),
];

#[test]
fn every_parsed_command_has_a_spec_and_the_expected_privilege() {
    for (line, privileged) in LINES {
        let cmd: Command = parse(line).unwrap_or_else(|e| panic!("{line}: {e}"));
        assert!(find(cmd.name()).is_some(), "{line} -> {}", cmd.name());
        assert_eq!(cmd.is_privileged(), *privileged, "{line}");
    }
}
