//! 只有写了 `place.` 解锁项的内容才会被锁，研究完成即放开；现有研究表一项都不锁。

use mw_research::{DoneSet, ResearchGraph};

#[test]
fn only_place_unlocks_lock_until_their_research_is_done() {
    let graph = ResearchGraph::parse(
        "research.new | 新内容 | 1 | casing_t1 | - | recipe.press_plate,place.new_machine_t5 | 5",
    )
    .unwrap();
    assert_eq!(graph.locked_places(&DoneSet::default()), ["new_machine_t5"]);
    let done: DoneSet = ["research.new".to_string()].into_iter().collect();
    assert!(graph.locked_places(&done).is_empty());
}

#[test]
fn shipped_research_locks_nothing_that_exists() {
    let graph = ResearchGraph::parse(include_str!("../data/research.txt")).unwrap();
    assert!(graph.locked_places(&DoneSet::default()).is_empty());
}
