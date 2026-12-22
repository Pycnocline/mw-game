use mw_filter::{ItemFacts, ParseError, Rule, MAX_CARDS};

fn item<'a>(key: &'a str, name: &'a str, category: &'a str, food: bool) -> ItemFacts<'a> {
    ItemFacts {
        key,
        name,
        category,
        stack: 64,
        food,
        tool: false,
    }
}

fn table() -> Vec<(u32, ItemFacts<'static>)> {
    vec![
        (3, item("iron_ingot", "铁锭", "material", false)),
        (1, item("ingot_lead", "铅锭", "material", false)),
        (2, item("berry", "浆果", "material", true)),
        (4, item("chest", "箱子", "device", false)),
    ]
}

fn select(rule: &str) -> Vec<u32> {
    Rule::parse(rule).unwrap().select(table().into_iter())
}

#[test]
fn white_black_and_join() {
    // 手算：名称含“锭”的是 1、3；去掉含“铅”的只剩 3。
    assert_eq!(select("white;all;name=锭;!name=铅"), [3]);
    assert_eq!(select("black;all;name=锭;!name=铅"), [1, 2, 4]);
    assert_eq!(select("white;any;food;cat=device"), [2, 4]);
    assert_eq!(select("white;any;item=berry;key=ingot"), [1, 2, 3]);
    assert_eq!(select("white;all;stack<65;tool"), Vec::<u32>::new());
}

#[test]
fn empty_rule_matches_nothing() {
    assert!(select("white;all").is_empty());
    assert_eq!(select("black;any"), [1, 2, 3, 4]);
}

#[test]
fn text_round_trips_with_escapes() {
    let text = "black;any;!name=a%3Bb%25;stack<16;food;!tool;cat=block;key=x;item=y";
    let rule = Rule::parse(text).unwrap();
    assert_eq!(rule.encode(), text);
}

#[test]
fn bad_text_is_refused_whole() {
    assert_eq!(Rule::parse("grey;all"), Err(ParseError::BadHead));
    assert_eq!(Rule::parse("white;one"), Err(ParseError::BadHead));
    assert_eq!(
        Rule::parse("white;all;food;name="),
        Err(ParseError::BadCard(1))
    );
    assert_eq!(
        Rule::parse("white;all;stack<x"),
        Err(ParseError::BadCard(0))
    );
    let many = format!("white;all{}", ";food".repeat(MAX_CARDS + 1));
    assert_eq!(Rule::parse(&many), Err(ParseError::TooLong));
}
