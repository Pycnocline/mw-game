use mw_economy::*;

const PAGE: &str = "---
id: crusher
title: '碎矿入门'
items: [crusher, base:stone]
mechanisms:
  - crushing
---
{{item:base:stone}}{{recipe:crush_copper}}
{{structure:mill}} {{order:mill_run}}";

#[test]
fn reference_validation_and_coverage() {
    let (meta, c) = parse_page(PAGE).unwrap();
    assert_eq!(meta.title, "碎矿入门");
    assert_eq!(meta.mechanisms, ["crushing"]);
    assert_eq!(
        c,
        [
            Component::Item("base:stone".into()),
            Component::Recipe("crush_copper".into()),
            Component::Structure("mill".into()),
            Component::OrderExample("mill_run".into())
        ]
    );
    let pages = [("one.md".into(), meta, c)];
    let mut u = Universe {
        items: &|s| matches!(s, "base:stone" | "crusher"),
        recipes: &|_| false,
        structures: &|s| s == "mill",
        orders: &|s| s == "mill_run",
    };
    let errors = check_pages(&pages, &u);
    assert_eq!(
        errors,
        [GuideError {
            path: "one.md".into(),
            missing: "crush_copper".into(),
            kind: "recipe"
        }]
    );
    u.recipes = &|s| s == "crush_copper";
    assert!(check_pages(&pages, &u).is_empty());
    assert_eq!(uncovered(&["crusher", "press"], &pages), ["press"]);
    for invalid in [
        PAGE.replace("recipe:", "price:"),
        PAGE.replace("}}", ""),
        PAGE.replace("title:", "id:"),
        PAGE.replace("---", ""),
    ] {
        assert!(parse_page(&invalid).is_err());
    }
}

#[test]
fn fallback_and_back_stack() {
    let pages = [parse_page(PAGE).unwrap().0];
    let q = [Quest {
        id: "build".into(),
        chapter: "g0".into(),
        goal: Goal::Place("crusher".into()),
        star: false,
        reward: Reward::Coins(1),
        optional: false,
    }];
    let h = help_for("crusher", &pages, &|_| true, &q);
    assert_eq!(h, Help::Guide("crusher".into()));
    let recipe = help_for("crusher", &[], &|_| true, &q);
    assert_eq!(recipe, Help::Recipe("crusher".into()));
    assert_eq!(
        help_for("crusher", &[], &|_| false, &q),
        Help::Quest("build".into())
    );
    assert_eq!(help_for("press", &[], &|_| false, &q), Help::None);
    let mut nav = Nav::default();
    nav.open(h.clone());
    nav.open(recipe);
    let mut nav = Nav::decode(&nav.encode()).unwrap();
    assert_eq!(nav.back(), Some(h));
    assert_eq!(nav.back(), None);
    assert!(Book::decode(&nav.encode()).is_err());
}
