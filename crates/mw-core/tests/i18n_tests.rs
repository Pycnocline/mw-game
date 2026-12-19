//! Integration tests for `mw_core::i18n`.

use mw_core::i18n::{LangTable, Locale, Localizer, TextMsg, DEFAULT_LOCALE};

#[test]
fn locale_parse_normalizes_and_validates() {
    let zh = Locale::parse(DEFAULT_LOCALE).unwrap();
    assert_eq!(zh.as_str(), "zh_cn");
    assert_eq!(zh.to_string(), "zh_cn");

    let en = Locale::parse("  EN_US ").unwrap();
    assert_eq!(en.as_str(), "en_us");

    assert!(Locale::parse("").is_err());
    assert!(Locale::parse("   ").is_err());
    assert!(Locale::parse("zh-CN").is_err());
    assert!(Locale::parse("en.us").is_err());
    assert!(Locale::parse("中文").is_err());

    let max = "a".repeat(32);
    assert!(Locale::parse(&max).is_ok());
    let too_long = "a".repeat(33);
    assert!(Locale::parse(&too_long).is_err());
}

#[test]
fn lang_table_parses_comments_escapes_and_rejects_bad_lines() {
    let src = "\
# leading comment
   # indented comment

ui.title = 示例=标题
block.base:stone = 石头
msg.multi = 第一行\\n第二行\\t缩进\\r\\\\路径
";
    let table = LangTable::from_text(src).unwrap();
    assert_eq!(table.len(), 3);
    assert!(!table.is_empty());
    assert_eq!(table.get("ui.title"), Some("示例=标题"));
    assert_eq!(table.get("block.base:stone"), Some("石头"));
    assert_eq!(table.get("msg.multi"), Some("第一行\n第二行\t缩进\r\\路径"));

    assert!(LangTable::from_text("missing_equals").is_err());
    assert!(LangTable::from_text("BAD.KEY = x").is_err());
    assert!(LangTable::from_text(" = empty_key").is_err());
    assert!(LangTable::from_text("a.b = x\\q").is_err());
    assert!(LangTable::from_text("a.b = trailing\\").is_err());
    assert!(LangTable::from_text("a.b = 1\na.b = 2\n").is_err());

    let mut dup = LangTable::new();
    assert!(dup.is_empty());
    dup.insert("k.1", "v1").unwrap();
    assert!(dup.insert("k.1", "v2").is_err());
    assert!(dup.insert("Invalid Key", "v").is_err());
}

#[test]
fn localizer_merges_layers_and_follows_fallback_chain() {
    let zh = Locale::parse("zh_cn").unwrap();
    let en = Locale::parse("en_us").unwrap();

    let zh_base = LangTable::from_text(
        "\
ui.ok = 确定
ui.cancel = 取消
ui.only_zh = 仅中文
",
    )
    .unwrap();
    let zh_pack = LangTable::from_text("ui.ok = 确认").unwrap();
    let en_base = LangTable::from_text("ui.ok = OK").unwrap();

    let mut loc = Localizer::new(en.clone(), zh.clone());
    loc.load_layer(&zh, &zh_base);
    loc.load_layer(&zh, &zh_pack);
    loc.load_layer(&en, &en_base);

    assert_eq!(loc.locale(), &en);
    assert_eq!(loc.fallback_locale(), &zh);

    // Active hit.
    assert_eq!(loc.tr("ui.ok"), "OK");
    // Fallback hit does not count as missing.
    assert_eq!(loc.tr("ui.only_zh"), "仅中文");
    assert!(loc.missing_keys().is_empty());

    // Peek does not record missing keys.
    assert_eq!(loc.tr_peek("ui.absent"), "ui.absent");
    assert!(loc.missing_keys().is_empty());

    // tr records missing keys.
    assert_eq!(loc.tr("ui.absent"), "ui.absent");
    assert!(loc.missing_keys().contains("ui.absent"));
    loc.clear_missing();
    assert!(loc.missing_keys().is_empty());

    // Switching to zh picks up the overriding pack layer.
    loc.set_locale(zh);
    assert_eq!(loc.tr("ui.ok"), "确认");
}

#[test]
fn interpolation_handles_named_positional_and_no_double_expansion() {
    let en = Locale::parse("en_us").unwrap();
    let table = LangTable::from_text(
        "\
msg.named = {player} gained {count} {item}
msg.pos = {0} -> {1} ({missing})
msg.safe = A={a}, B={b}
msg.brace = literal {unclosed and {} and {x{0}}
msg.tail = tail {open
",
    )
    .unwrap();
    let mut loc = Localizer::new(en.clone(), en.clone());
    loc.load_layer(&en, &table);

    let msg = TextMsg::new("msg.named")
        .with_arg("player", "p1")
        .with_arg("count", "3")
        .with_arg("item", "iron");
    assert_eq!(loc.format_msg(&msg), "p1 gained 3 iron");

    assert_eq!(
        loc.tr_args("msg.pos", &[("", "start"), ("", "end")]),
        "start -> end ({missing})"
    );

    // Substituted `{b}` must not expand to the value of `b`.
    assert_eq!(
        loc.tr_args("msg.safe", &[("a", "{b}"), ("b", "BOOM")]),
        "A={b}, B=BOOM"
    );

    assert_eq!(
        loc.tr_args("msg.brace", &[("", "ok")]),
        "literal {unclosed and {} and {xok}"
    );
    assert_eq!(loc.tr_args("msg.tail", &[("open", "NO")]), "tail {open");
    // Missing key falls back to key name itself.
    assert_eq!(loc.tr_args("msg.unknown", &[("k", "v")]), "msg.unknown");
}
