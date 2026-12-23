//! `/gravity` 的解析。

use mw_chat::{parse, Command};

#[test]
fn parses_gravity_values_and_toggle() {
    for (line, want) in [
        ("/gravity", None),
        ("/gravity 32", Some(true)),
        ("/gravity 20", Some(false)),
    ] {
        assert_eq!(parse(line), Ok(Command::Gravity(want)), "{line}");
    }
    assert!(parse("/gravity 10").is_err());
}
