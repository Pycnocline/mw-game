use mw_filter::ItemFacts;
use mw_script::{select, ScriptError, MAX_SOURCE};

const ITEMS: [(&str, &str, &str, u32, bool); 4] = [
    ("iron_ingot", "铁锭", "material", 64, false),
    ("lead_ingot", "铅锭", "material", 64, false),
    ("bread", "面包", "other", 64, true),
    ("iron_pickaxe", "铁镐", "tool", 1, false),
];

fn facts() -> impl Iterator<Item = (u32, ItemFacts<'static>)> {
    ITEMS
        .iter()
        .enumerate()
        .map(|(i, &(key, name, category, stack, food))| {
            let facts = ItemFacts {
                key,
                name,
                category,
                stack,
                food,
                tool: category == "tool",
            };
            (i as u32, facts)
        })
}

fn run(source: &str) -> Result<Vec<u32>, ScriptError> {
    select(source, facts())
}

#[test]
fn accept_picks_items_by_their_properties() {
    let source = r#"
        local banned = { lead_ingot = true }
        function accept(item)
            if banned[item.key] then return false end
            return item.name:find("锭") ~= nil or item.food or item.stack < 2
        end
    "#;
    assert_eq!(run(source), Ok(vec![0, 2, 3]));
    assert_eq!(run("function accept(item) end"), Ok(vec![]));
}

#[test]
fn mistakes_are_reported_with_their_line() {
    assert!(matches!(
        run("function accept(item)\n  retur true\nend"),
        Err(ScriptError::Syntax { line: Some(2), .. })
    ));
    assert!(matches!(
        run("function accept(item)\n  return item.nothing.field\nend"),
        Err(ScriptError::Runtime { line: Some(2), .. })
    ));
    assert_eq!(run("local x = 1"), Err(ScriptError::NoAccept));
    let long = format!("--{}", "x".repeat(MAX_SOURCE));
    assert_eq!(run(&long), Err(ScriptError::TooLong));
}

#[test]
fn endless_loops_stop_even_when_the_script_swallows_errors() {
    for source in [
        "while true do end",
        "function accept() while true do end end",
        "function accept() pcall(function() while true do end end) return true end",
        "function accept() while true do pcall(function() while true do end end) end end",
    ] {
        assert_eq!(run(source), Err(ScriptError::Budget), "{source}");
    }
}

#[test]
fn memory_is_capped() {
    let source = "function accept() local t = {} while true do t[#t + 1] = string.rep('x', 100000) .. #t end end";
    assert_eq!(run(source), Err(ScriptError::Memory));
}

#[test]
fn the_sandbox_has_no_way_out() {
    let source = r#"
        function accept()
            assert(os == nil and io == nil and require == nil and loadstring == nil)
            assert(math.random == nil and print == nil and getfenv == nil)
            return true
        end
    "#;
    assert_eq!(run(source), Ok(vec![0, 1, 2, 3]));
    assert!(run("function accept(item) item.key = 'x' return true end").is_err());
}
