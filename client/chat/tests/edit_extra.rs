//! 几何体、工具、笔刷、错误输入、Tab 补全与词条完整性测试。

use mw_chat::EditBrushCmd as Br;
use mw_chat::EditCmd as E;
use mw_chat::*;
use std::collections::HashSet;

fn edit(s: &str) -> EditCmd {
    match parse(s).unwrap_or_else(|e| panic!("{s}: {e}")) {
        Command::Edit(c) => c,
        other => panic!("{s}: expected Edit, got {other:?}"),
    }
}

fn p(s: &str) -> String {
    s.into()
}

#[test]
fn parses_shapes_tools_history_and_brush() {
    assert_eq!(
        edit("//sphere stone 4"),
        E::Sphere {
            pattern: p("stone"),
            radii: [4, 4, 4],
            hollow: false
        }
    );
    assert_eq!(
        edit("//hsphere glass 3 5 2"),
        E::Sphere {
            pattern: p("glass"),
            radii: [3, 5, 2],
            hollow: true
        }
    );
    assert_eq!(
        edit("//cyl clay 3"),
        E::Cyl {
            pattern: p("clay"),
            rx: 3,
            rz: 3,
            height: 1,
            hollow: false
        }
    );
    assert_eq!(
        edit("//hcyl clay 3 6"),
        E::Cyl {
            pattern: p("clay"),
            rx: 3,
            rz: 3,
            height: 6,
            hollow: true
        }
    );
    assert_eq!(
        edit("//cyl clay 2 4 5"),
        E::Cyl {
            pattern: p("clay"),
            rx: 2,
            rz: 4,
            height: 5,
            hollow: false
        }
    );
    assert_eq!(
        edit("//pyramid sand 5"),
        E::Pyramid {
            pattern: p("sand"),
            size: 5,
            hollow: false
        }
    );
    assert_eq!(
        edit("//hpyramid sand 5"),
        E::Pyramid {
            pattern: p("sand"),
            size: 5,
            hollow: true
        }
    );
    assert_eq!(edit("//smooth"), E::Smooth { iterations: 1 });
    assert_eq!(edit("//smooth 3"), E::Smooth { iterations: 3 });
    assert_eq!(edit("//naturalize"), E::Naturalize);
    assert_eq!(edit("//drain 6"), E::Drain { radius: 6 });
    assert_eq!(edit("//undo"), E::Undo { steps: 1 });
    assert_eq!(edit("//undo 4"), E::Undo { steps: 4 });
    assert_eq!(edit("//redo"), E::Redo { steps: 1 });
    assert_eq!(edit("//redo 2"), E::Redo { steps: 2 });
    assert_eq!(edit("//wand"), E::Wand(None));
    assert_eq!(edit("//wand on"), E::Wand(Some(true)));
    assert_eq!(edit("//wand off"), E::Wand(Some(false)));
    assert_eq!(edit("//brush off"), E::Brush(Br::Off));
    assert_eq!(edit("//brush none"), E::Brush(Br::Off));
    assert_eq!(
        edit("//brush s stone 4"),
        E::Brush(Br::Sphere {
            pattern: p("stone"),
            radius: 4
        })
    );
    assert_eq!(
        edit("//brush cyl sand 2 5"),
        E::Brush(Br::Cyl {
            pattern: p("sand"),
            radius: 2,
            height: 5
        })
    );
    assert_eq!(
        edit("//brush smooth 3 2"),
        E::Brush(Br::Smooth {
            radius: 3,
            iterations: 2
        })
    );
}

#[test]
fn rejects_invalid_edit_inputs() {
    let bad_inputs = [
        "//unknown",
        "//pos1 1 2",
        "//pos2 bad 0 0",
        "//sel extra",
        "//expand",
        "//expand nope",
        "//inset -x 2",
        "//set",
        "//replace",
        "//replace a b c",
        "//hollow 0",
        "//hollow abc",
        "//stack 0",
        "//paste -z",
        "//rotate 45",
        "//rotate abc",
        "//sphere stone 0",
        "//sphere stone 1 2",
        "//cyl stone 0",
        "//pyramid stone 0",
        "//smooth 0",
        "//drain 0",
        "//undo 0",
        "//redo 0",
        "//wand maybe",
        "//brush",
        "//brush sphere stone 0",
        "//brush unknown",
    ];
    for s in bad_inputs {
        assert!(parse(s).is_err(), "expected error for {s}");
    }
    assert_eq!(Command::Edit(E::Help).name(), "edit");
    assert!(Command::Edit(E::Help).is_privileged());
}

#[test]
fn suggest_for_edit_and_privilege_gating() {
    let all = spec::suggest_for("//", true);
    assert!(all.contains(&"//sphere".to_string()) && all.contains(&"//pos1".to_string()));
    assert_eq!(spec::suggest_for("//sp", true), vec!["//sphere"]);
    assert_eq!(
        spec::suggest_for("//brush s", true),
        vec!["//brush smooth", "//brush sphere"]
    );
    assert_eq!(spec::suggest_for("/edit sp", true), vec!["/edit sphere"]);
    assert_eq!(
        spec::suggest_for("/e wa", true),
        vec!["/e walls", "/e wand"]
    );
    assert_eq!(
        spec::suggest_for("/e wand ", true),
        vec!["/e wand off", "/e wand on"]
    );
    for line in ["//", "//sp", "/edit ", "/e "] {
        assert!(spec::suggest_for(line, false).is_empty(), "{line}");
    }
}

#[test]
fn edit_lang_keys_exist_without_duplicates() {
    let zh = include_str!("../../../assets/packs/default/lang/zh_cn.txt");
    let en = include_str!("../../../assets/packs/default/lang/en_us.txt");
    let required = [
        "chat.cmd.edit.usage",
        "chat.cmd.edit.help",
        "chat.err.edit_usage",
        "play.sculpt.pos1",
        "play.sculpt.pos2",
        "play.sculpt.cleared",
        "play.sculpt.size",
        "play.sculpt.distr_empty",
        "play.sculpt.distr_header",
        "play.sculpt.expanded",
        "play.sculpt.contracted",
        "play.sculpt.shifted",
        "play.sculpt.inset",
        "play.sculpt.outset",
        "play.sculpt.done",
        "play.sculpt.done_skipped",
        "play.sculpt.copied",
        "play.sculpt.cut",
        "play.sculpt.rotated",
        "play.sculpt.flipped",
        "play.sculpt.undone",
        "play.sculpt.redone",
        "play.sculpt.wand_on",
        "play.sculpt.wand_off",
        "play.sculpt.brush_set",
        "play.sculpt.brush_off",
        "play.sculpt.denied",
        "play.sculpt.remote_unsupported",
        "play.sculpt.no_selection",
        "play.sculpt.no_clipboard",
        "play.sculpt.empty_history",
        "play.sculpt.too_large",
        "play.sculpt.out_of_bounds",
        "play.sculpt.unloaded",
        "play.sculpt.stateful",
        "play.sculpt.invalid",
        "play.sculpt.help",
    ];
    for (name, text) in [("zh_cn", zh), ("en_us", en)] {
        let mut seen = HashSet::new();
        for line in text
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
        {
            let (k, _) = line
                .split_once('=')
                .unwrap_or_else(|| panic!("{name}: {line}"));
            assert!(seen.insert(k.trim()), "{name}: duplicate key {}", k.trim());
        }
        for key in required {
            assert!(seen.contains(key), "{name}: missing key {key}");
        }
    }
}
