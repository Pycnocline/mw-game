//! 任务引导玩法验收：读分片，驱动 `tools_quest_guidance` 与既有任务账本。
//! 期望值取自 Issue 说明列（五种类型、最多 3 个追踪、专题不阻挡主线等）并手工推导。

use mw_economy::tools_quest_guidance::*;
use mw_economy::*;
use serde_json::Value;
use std::collections::BTreeSet;

fn read(rel: &str) -> Value {
    let path = format!("{}/../mw-content/data/{rel}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn entry(id: &str) -> Value {
    read("shards/tools-quest-guidance/shard.json")["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id)
        .unwrap_or_else(|| panic!("缺少 {id}"))
        .clone()
}

fn quest(id: &str, chapter: &str, goal: Goal, star: bool, optional: bool) -> Quest {
    Quest {
        id: id.into(),
        chapter: chapter.into(),
        goal,
        star,
        reward: Reward::Coins(coin_reward(star)),
        optional,
    }
}

#[test]
fn shard_covers_plan_exactly() {
    let want: BTreeSet<String> = read("shard-plan.json")["tools-quest-guidance"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    let have: BTreeSet<String> = read("shards/tools-quest-guidance/shard.json")["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(want.len(), 23);
    assert_eq!(want, have);
}

#[test]
fn exactly_five_task_types_and_they_never_take_items() {
    let keys: Vec<_> = TaskType::ALL.iter().map(|t| t.key()).collect();
    assert_eq!(keys, ["observe", "craft", "place", "reach", "deliver"]);
    assert_eq!(TaskType::parse("collect"), None);
    for t in TaskType::ALL {
        assert_eq!(TaskType::parse(t.key()), Some(t));
        assert!(!t.consumes_items());
        let e = entry(&format!("base:quest_task_{}", t.key()));
        assert_eq!(e["fields"]["consumes_items"], false);
        assert_eq!(e["fields"]["judged_by"], "game_event");
    }
    let goals = [
        (Goal::Obtain("x".into()), TaskType::Observe),
        (Goal::Form("x".into()), TaskType::Craft),
        (Goal::Place("x".into()), TaskType::Place),
        (Goal::Reach("x".into()), TaskType::Reach),
        (
            Goal::Deliver {
                item: "x".into(),
                qty: 3,
            },
            TaskType::Deliver,
        ),
    ];
    for (g, t) in goals {
        assert_eq!(TaskType::of_goal(&g), t);
    }
}

#[test]
fn chapters_match_shard_and_topics_do_not_block_mainline() {
    assert_eq!(SANDBOX_CHAPTERS.len() + INDUSTRY_CHAPTERS.len(), 10);
    assert_eq!(TOPIC_CHAPTERS.len(), 6);
    for (i, c) in SANDBOX_CHAPTERS
        .iter()
        .chain(&INDUSTRY_CHAPTERS)
        .enumerate()
    {
        assert!(is_mainline(c));
        let e = entry(&format!("base:chapter_{c}"));
        assert_eq!(e["fields"]["mainline"], true);
        assert_eq!(e["fields"]["order"], (i % 5) as u64);
        assert_eq!(
            e["fields"]["stage"],
            if i < 5 { "sandbox" } else { "industry" }
        );
    }
    for c in TOPIC_CHAPTERS {
        assert!(!is_mainline(c) && stage_of(c) == Some(Stage::Topic));
        let e = entry(&format!("base:chapter_{c}"));
        assert_eq!(e["fields"]["optional"], true);
        assert_eq!(e["fields"]["blocks_mainline"], false);
    }
    assert_eq!(stage_of("g9"), None);

    let qs = [
        quest("a", "g0", Goal::Obtain("log".into()), true, false),
        quest("b", "g0", Goal::Place("bench".into()), false, false),
        quest("c", "g1", Goal::Reach("hill".into()), false, true),
        quest("t", "combat", Goal::Form("turret".into()), false, false),
    ];
    let mut book = Book::default();
    assert_eq!(chapter_progress(&qs, &book, "g0"), (0, 2));
    assert_eq!(key_tasks(&qs, "g0"), ["a"]);
    // 专题任务未做，主线只差 a、b；可选主线任务 c 也不计。
    assert_eq!(mainline_pending(&qs, &book), ["a", "b"]);
    book.apply(&qs, 1, 1, &Event::Obtained("log".into()));
    book.apply(&qs, 2, 1, &Event::Placed("bench".into()));
    assert_eq!(chapter_progress(&qs, &book, "g0"), (2, 2));
    assert!(mainline_pending(&qs, &book).is_empty());
    assert_eq!(chapter_progress(&qs, &book, "combat"), (0, 1));
}

#[test]
fn quest_book_observes_without_taking_items_and_keeps_required_firsts() {
    assert_eq!(QUEST_BOOK_FROM_MS, 0);
    let e = entry("base:quest_book");
    assert_eq!(e["fields"]["from_ms"], 0);
    assert_eq!(e["fields"]["confiscates_items"], false);
    // 交付只是被观察到，账本不持有任何物品；奖励不能是主线必需首件。
    let mut q = quest(
        "d",
        "g2",
        Goal::Deliver {
            item: "plate".into(),
            qty: 4,
        },
        false,
        false,
    );
    let mut book = Book::default();
    assert!(
        book.apply(
            &[q.clone()],
            1,
            1,
            &Event::Delivered {
                item: "plate".into(),
                qty: 4
            }
        ) == ["d"]
    );
    let firsts: BTreeSet<String> = ["base:furnace".to_owned()].into();
    assert!(check_rewards(&[q.clone()], &firsts).is_empty());
    q.reward = Reward::Items(vec![("base:furnace".into(), 1)]);
    assert_eq!(check_rewards(&[q], &firsts).len(), 1);
}

#[test]
fn tracker_shows_at_most_three_and_closes_in_one_key() {
    assert_eq!(MAX_TRACKED, 3);
    let t = entry("base:ui_quest_tracker");
    assert_eq!(t["fields"]["max_tracked"], 3);
    assert_eq!(t["fields"]["one_key_close"], true);
    let qs = [
        quest("a", "g0", Goal::Obtain("log".into()), false, false),
        quest("b", "g0", Goal::Place("bench".into()), false, false),
        quest("c", "g0", Goal::Reach("hill".into()), false, false),
        quest("d", "g0", Goal::Reach("lake".into()), false, false),
    ];
    let mut book = Book::default();
    let mut tr = Tracker::default();
    for id in ["a", "b", "c"] {
        assert_eq!(tr.track(id), Ok(()));
    }
    assert_eq!(tr.track("d"), Err(TrackError::Full));
    assert_eq!(tr.track("a"), Err(TrackError::Already));
    assert_eq!(tr.visible(&book), ["a", "b", "c"]);
    // 完成的任务自动移出，腾出位置。
    book.apply(&qs, 1, 1, &Event::Obtained("log".into()));
    assert_eq!(tr.visible(&book), ["b", "c"]);
    assert_eq!(tr.track("d"), Ok(()));
    assert!(tr.untrack("b") && !tr.untrack("b"));
    assert_eq!(tr.visible(&book), ["c", "d"]);
    tr.close_all();
    assert!(tr.visible(&book).is_empty());
}

#[test]
fn direction_hint_points_from_player_to_target() {
    assert_eq!(direction_hint((0, 0), (10, 0)), Some((1, 0)));
    assert_eq!(direction_hint((5, 5), (2, 9)), Some((-1, 1)));
    assert_eq!(direction_hint((3, 3), (3, 0)), Some((0, -1)));
    assert_eq!(direction_hint((3, 3), (3, 3)), None);
}
