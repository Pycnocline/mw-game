//! `/setblock` 的解析：绝对与相对坐标、参数个数、权限标记。

use mw_chat::parse;

#[test]
fn setblock_takes_absolute_and_relative_coordinates() {
    use mw_chat::{Command, Coord};
    assert_eq!(
        parse("/setblock 12 70 -4 stone").unwrap(),
        Command::SetBlock {
            at: [Coord::Abs(12.), Coord::Abs(70.), Coord::Abs(-4.)],
            block: "stone".into()
        }
    );
    assert_eq!(
        parse("/setblock ~ ~2 ~-3 Base:Dirt").unwrap(),
        Command::SetBlock {
            at: [Coord::Rel(0.), Coord::Rel(2.), Coord::Rel(-3.)],
            block: "base:dirt".into()
        }
    );
    assert!(parse("/setblock 1 2 3").is_err());
    assert!(parse("/setblock a b c stone").is_err());
    assert!(Command::SetBlock {
        at: [Coord::Abs(0.); 3],
        block: String::new()
    }
    .is_privileged());
}
