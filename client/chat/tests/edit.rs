//! 选区、信息、区域操作与剪贴板编辑命令的解析测试。

use mw_chat::EditCmd as E;
use mw_chat::*;

fn edit(s: &str) -> EditCmd {
    match parse(s).unwrap_or_else(|e| panic!("{s}: {e}")) {
        Command::Edit(c) => c,
        other => panic!("{s}: expected Edit, got {other:?}"),
    }
}

fn d(s: &str) -> Option<String> {
    Some(s.into())
}

fn p(s: &str) -> String {
    s.into()
}

#[test]
fn parses_selection_and_info_commands() {
    assert_eq!(edit("//"), E::Help);
    assert_eq!(edit("//   "), E::Help);
    assert_eq!(edit("//help"), E::Help);
    assert_eq!(edit("/edit"), E::Help);
    assert_eq!(edit("/e"), E::Help);
    assert_eq!(edit("//pos1"), E::Pos1(None));
    assert_eq!(
        edit("//pos1 1 ~2 -3"),
        E::Pos1(Some([Coord::Abs(1.0), Coord::Rel(2.0), Coord::Abs(-3.0)]))
    );
    assert_eq!(
        edit("/edit pos2 ~ ~ ~"),
        E::Pos2(Some([Coord::Rel(0.0); 3]))
    );
    assert_eq!(edit("/e pos2"), E::Pos2(None));
    assert_eq!(edit("//sel"), E::Sel);
    assert_eq!(edit("//desel"), E::Sel);
    assert_eq!(edit("//size"), E::Size);
    assert_eq!(edit("//distr"), E::Distr);
    let (amount, dir) = (4, d("up"));
    assert_eq!(edit("//expand 4"), E::Expand { amount, dir: None });
    assert_eq!(edit("//expand 4 Up"), E::Expand { amount, dir });
    assert_eq!(
        edit("//contract 2 north"),
        E::Contract {
            amount: 2,
            dir: d("north")
        }
    );
    assert_eq!(
        edit("//shift -3"),
        E::Shift {
            amount: -3,
            dir: None
        }
    );
    let (amount, horiz) = (2, true);
    assert_eq!(
        edit("//inset 2"),
        E::Inset {
            amount,
            horiz: false
        }
    );
    assert_eq!(edit("//inset -h 2"), E::Inset { amount, horiz });
    assert_eq!(edit("//inset 2 -h"), E::Inset { amount, horiz });
    assert_eq!(edit("//outset -h 5"), E::Outset { amount: 5, horiz });
}

#[test]
fn parses_region_and_clipboard_commands() {
    assert_eq!(
        edit("//set stone"),
        E::Set {
            pattern: p("stone")
        }
    );
    assert_eq!(
        edit("/edit replace stone"),
        E::Replace {
            from: None,
            to: p("stone")
        }
    );
    assert_eq!(
        edit("//replace Dirt Stone"),
        E::Replace {
            from: d("dirt"),
            to: p("stone")
        }
    );
    assert_eq!(
        edit("//walls brick"),
        E::Walls {
            pattern: p("brick")
        }
    );
    assert_eq!(
        edit("//faces glass"),
        E::Faces {
            pattern: p("glass")
        }
    );
    assert_eq!(
        edit("//hollow"),
        E::Hollow {
            thickness: 1,
            pattern: None
        }
    );
    assert_eq!(
        edit("//hollow 2"),
        E::Hollow {
            thickness: 2,
            pattern: None
        }
    );
    assert_eq!(
        edit("//hollow 2 air"),
        E::Hollow {
            thickness: 2,
            pattern: d("air")
        }
    );
    assert_eq!(edit("//overlay turf"), E::Overlay { pattern: p("turf") });
    assert_eq!(
        edit("//line oak_log"),
        E::Line {
            pattern: p("oak_log")
        }
    );
    assert_eq!(
        edit("//stack 3"),
        E::Stack {
            count: 3,
            dir: None
        }
    );
    assert_eq!(
        edit("//stack 3 east"),
        E::Stack {
            count: 3,
            dir: d("east")
        }
    );
    assert_eq!(edit("//move 5"), E::Move { dist: 5, dir: None });
    assert_eq!(
        edit("//move 5 down"),
        E::Move {
            dist: 5,
            dir: d("down")
        }
    );
    assert_eq!(edit("//copy"), E::Copy);
    assert_eq!(edit("//cut"), E::Cut);
    assert_eq!(edit("//paste"), E::Paste { ignore_air: false });
    assert_eq!(edit("//paste -a"), E::Paste { ignore_air: true });
    for deg in [90, -90, 180, 270] {
        assert_eq!(edit(&format!("//rotate {deg}")), E::Rotate { degrees: deg });
    }
    assert_eq!(edit("//flip"), E::Flip { dir: None });
    assert_eq!(edit("//flip West"), E::Flip { dir: d("west") });
}
