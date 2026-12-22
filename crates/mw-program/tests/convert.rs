use mw_program::*;

struct Table;

const ITEMS: [(&str, &str); 3] = [
    ("iron_ingot", "铁锭"),
    ("copper_ingot", "铜锭"),
    ("odd", "带 空格"),
];

impl Names for Table {
    fn name(&self, key: &str) -> Option<&str> {
        ITEMS.iter().find(|i| i.0 == key).map(|i| i.1)
    }
    fn key(&self, word: &str) -> Option<&str> {
        ITEMS
            .iter()
            .find(|i| i.0 == word || i.1 == word)
            .map(|i| i.0)
    }
}

const SOURCE: &str = "\
每 1 秒
  从 矿箱 到 熔炉 只要 名称含 \"矿\"
  从 矿箱, 备用箱 到 熔炉 不要 铁锭 或 \"带 空格\" 或 非 类别 材料 每次 16 留 8 补到 64
  如果 仓库 里 铁锭 少于 100
    从 铁料箱 到 熔炉
  否则
    如果 仓库, 备用箱 里 不要 能吃 且 是工具 且 叠放少于 16 且 代号含 \"ore\" 至少 5
      从 熔炉 到 仓库
    结束
  结束
结束
每 30 秒
结束
";

#[test]
fn the_three_forms_describe_the_same_program() {
    let parsed = parse_sentence(SOURCE, &Table).unwrap();
    assert!(!parsed.comments);
    let program = parsed.program;
    assert_eq!(print_sentence(&program, &Table), SOURCE);
    let luau = to_luau(&program);
    assert!(luau.contains("move(\"矿箱\", \"熔炉\", { filter = \"white;all;name=矿\" })"));
    assert_eq!(from_luau(&luau).unwrap().program, program);
}

#[test]
fn comments_are_noticed_before_they_are_lost() {
    let s = parse_sentence("# 备注\n每 2 秒 # 尾注\n从 a 到 b\n结束", &Table).unwrap();
    assert!(s.comments);
    let l =
        from_luau("--[[ 多行\n备注 ]]\nevery(2, function() -- 尾注\nmove('a','b') end)").unwrap();
    assert!(l.comments);
    assert_eq!(l.program, s.program);
}

#[test]
fn free_form_luau_is_refused_at_its_line() {
    for (source, line) in [
        ("local x = 1", 1),
        ("every(1, function()\n  for i = 1, 3 do end\nend)", 2),
        (
            "every(1, function()\n  move(\"a\", \"b\")\n  move(\"a\" .. \"x\", \"b\")\nend)",
            3,
        ),
    ] {
        assert_eq!(from_luau(source).unwrap_err().line, line, "{source}");
    }
}

#[test]
fn mistakes_and_limits_are_reported() {
    let at = |s: &str| parse_sentence(s, &Table).unwrap_err().line;
    assert_eq!(at("每 1 秒\n  从 a 到 b 只要 金锭\n结束"), 2);
    assert_eq!(at("每 1 秒\n  从 a b\n结束"), 2);
    assert_eq!(
        at("每 1 秒\n  从 a 到 b 只要 铁锭 且 铜锭 或 铁锭\n结束"),
        2
    );
    assert_eq!(at("每 0 秒\n结束"), 0);
    assert_eq!(at("每 1 秒\n从 a 到 b"), 2);
    let many = format!("每 1 秒\n{}结束", "从 a 到 b\n".repeat(MAX_STATEMENTS + 1));
    assert_eq!(at(&many), 0);
}
