mod common;

use common::hash;
const SAMPLE: &str = include_str!("../data/research.txt");
use mw_research::{DoneSet, GraphError, ResearchGraph as Graph};
use std::{collections::BTreeSet, fmt::Write};

#[test]
fn sample_dependencies_and_unlocked_recipes() {
    let g = Graph::parse(SAMPLE).unwrap();
    let root = "research.press_t3";
    let line = "research.line_t3";
    let empty = DoneSet::default();
    assert_eq!(g.layers(), [vec![root], vec![line]]);
    assert_eq!(g.get(line).unwrap().min_tier, 3);
    assert!(g.available(root, &empty));
    assert!(!g.available(line, &empty));
    assert_eq!(g.blocked_by(line, &empty), [root]);
    assert_eq!(g.path_to(line, &empty), [root, line]);
    assert_eq!(g.needed_for("recipe.press_plate"), Some(root));
    let first: DoneSet = [root.to_owned()].into_iter().collect();
    assert!(!g.available(root, &first));
    assert!(g.available(line, &first));
    assert_eq!(g.path_to(line, &first), [line]);
    assert_eq!(
        g.unlocked_recipes(&first),
        ["recipe.press_plate", "recipe.press_rod"]
    );
    assert!(!g.recipe_unlocked("unknown", &first));
    assert!(g.path_to("unknown", &first).is_empty());
    assert!(g.isolated().is_empty());
    let g = Graph::parse("test|单项|1|-|-|-|0").unwrap();
    assert_eq!(g.isolated(), ["test"]);
}

#[test]
fn precise_data_errors() {
    use GraphError::*;
    let bad = |s: &str| Graph::parse(s).unwrap_err();
    assert_eq!(
        bad(&SAMPLE.replace("| - |", "| research.line_t3 |")),
        Cycle(vec!["research.line_t3".into(), "research.press_t3".into()])
    );
    assert_eq!(
        bad(&SAMPLE.replace("6000", "0")),
        ZeroCost("research.press_t3".into())
    );
    assert_eq!(
        bad(&SAMPLE.repeat(2)),
        DuplicateId("research.press_t3".into())
    );
    assert_eq!(
        bad("a|A|1|-|missing|-|0"),
        UnknownPrereq {
            id: "a".into(),
            prereq: "missing".into()
        }
    );
    assert_eq!(bad("a|A|1|-|a|-|0"), Cycle(vec!["a".into()]));
    for s in [
        "a|incomplete",
        "a|A|1|-|b,|-|0",
        "a|A|1|-|-|-|256",
        "a|A|18446744073709551615|-|-|-|0",
        "a|A|1|x,y|-|-|0",
        "a|A|1|-| |- |3",
        "a|A|1|-|-|r|1\nb|B|1|-|-|r|2",
    ] {
        assert!(matches!(bad(s), Parse { .. }), "{s}");
    }
}

fn graph(seed: u64, cyclic: bool) -> String {
    let mut text = String::new();
    for i in (0..18).rev() {
        let mut deps = Vec::new();
        for j in 0..i {
            if hash(seed * 1000 + i * 20 + j) < 1200 || (i % 3 == 0 && i == j + 3) {
                deps.push(format!("n{j:02}"));
            }
        }
        if i == 0 && cyclic {
            deps.push("n15".to_owned());
        }
        if deps.is_empty() {
            deps.push("-".into());
        }
        writeln!(text, "n{i:02}|test|1|-|{}|-|1", deps.join(",")).unwrap();
    }
    text
}

#[test]
fn randomized_dags_and_real_cycle_witnesses() {
    for seed in 0..500 {
        let g = Graph::parse(&graph(seed, false)).unwrap();
        let mut earlier = BTreeSet::new();
        for level in g.layers() {
            assert!(level.is_sorted());
            for id in &level {
                let node = g.get(id).unwrap();
                assert!(node.requires.iter().all(|p| earlier.contains(p.as_str())));
                let mut seen = BTreeSet::new();
                for k in g.path_to(id, &DoneSet::default()) {
                    assert!(g
                        .get(k)
                        .unwrap()
                        .requires
                        .iter()
                        .all(|p| seen.contains(p.as_str())));
                    assert!(seen.insert(k));
                }
                assert!(seen.contains(id));
            }
            earlier.extend(level);
        }
        assert_eq!(earlier.len(), 18);
        let Err(GraphError::Cycle(path)) = Graph::parse(&graph(seed, true)) else {
            panic!("seed {seed}");
        };
        assert_eq!(path.first(), path.iter().min());
        for (a, b) in path.iter().zip(path.iter().cycle().skip(1)) {
            assert!((a == "n15" && b == "n00") || g.get(b).unwrap().requires.contains(a));
        }
    }
}
