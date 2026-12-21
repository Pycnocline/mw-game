//! 六种任务类型、提交台与观察台。

use crate::common::*;
use mw_economy::tools_quest_guidance_later::*;

#[test]
fn six_task_kinds_progress_by_events() {
    let keys: Vec<_> = TaskKind::ALL.iter().map(|k| k.key()).collect();
    assert_eq!(
        keys,
        ["hunt", "break", "fluid", "tame", "interact", "checkbox"]
    );
    assert_eq!(TaskKind::parse("deliver"), None);
    for k in TaskKind::ALL {
        assert_eq!(TaskKind::parse(k.key()), Some(k));
        assert_eq!(
            entry(&format!("base:quest_task_{}", k.key()))["fields"]["key"],
            k.key()
        );
    }
    let tasks = [
        task(
            "h",
            LaterGoal::Hunt {
                mob: "base:mob_crawler".into(),
                qty: 3,
            },
        ),
        task(
            "b",
            LaterGoal::Break {
                block: "base:ore".into(),
                qty: 2,
            },
        ),
        task(
            "f",
            LaterGoal::Fluid {
                fluid: "base:water".into(),
                amount: 500,
            },
        ),
        task(
            "t",
            LaterGoal::Tame {
                mob: "base:fauna_work_hound".into(),
            },
        ),
        task(
            "i",
            LaterGoal::Interact {
                target: "base:bench".into(),
            },
        ),
        task("c", LaterGoal::Checkbox),
    ];
    for (t, k) in tasks.iter().zip(TaskKind::ALL) {
        assert_eq!(t.goal.kind(), k);
    }
    let mut book = TaskBoard::default();
    // 击败 3 只：前两只只累计，第三只完成；别的生物不算。
    assert!(book
        .apply(&tasks, 1, 7, &killed("base:mob_crawler"))
        .is_empty());
    assert!(book
        .apply(&tasks, 2, 7, &killed("base:mob_glider"))
        .is_empty());
    assert!(book
        .apply(&tasks, 3, 7, &killed("base:mob_crawler"))
        .is_empty());
    assert_eq!(book.progress("h"), 2);
    assert_eq!(book.apply(&tasks, 4, 8, &killed("base:mob_crawler")), ["h"]);
    assert_eq!(book.done_by("h"), Some(8));
    // 同一事件编号重放无效；完成后不再累计。
    assert!(book
        .apply(&tasks, 4, 8, &killed("base:mob_crawler"))
        .is_empty());
    assert_eq!(book.progress("h"), 3);
    // 挖掘 2 块。
    let broke = LaterEvent::Broke("base:ore".into());
    book.apply(&tasks, 5, 7, &broke);
    assert_eq!(book.apply(&tasks, 6, 7, &broke), ["b"]);
    // 驯服、交互、自报各一次即完成。
    assert_eq!(
        book.apply(
            &tasks,
            7,
            7,
            &LaterEvent::Tamed("base:fauna_work_hound".into())
        ),
        ["t"]
    );
    assert_eq!(
        book.apply(&tasks, 8, 7, &LaterEvent::Used("base:bench".into())),
        ["i"]
    );
    assert_eq!(book.apply(&tasks, 9, 7, &LaterEvent::Confirmed), ["c"]);
    assert_eq!(book.done_by("f"), None);
}

#[test]
fn fluid_goes_through_the_submit_station_and_never_swallows_extras() {
    let need = Need {
        key: "base:water".into(),
        qty: 500,
    };
    // 差 100 到数：交 150 只收 100，退回 50，自动勾选。
    let s = submit(&need, 400, "base:water", 150);
    assert_eq!((s.taken, s.returned, s.complete), (100, 50, true));
    // 没要求的东西全部退回，不勾选。
    let s = submit(&need, 0, "base:lava", 80);
    assert_eq!((s.taken, s.returned, s.complete), (0, 80, false));
    let s = submit(&need, 100, "base:water", 200);
    assert_eq!((s.taken, s.returned, s.complete), (200, 0, false));

    let tasks = [task(
        "f",
        LaterGoal::Fluid {
            fluid: "base:water".into(),
            amount: 500,
        },
    )];
    let mut book = TaskBoard::default();
    let s = book.submit_fluid(&tasks, 1, 7, "f", "base:water", 300);
    assert_eq!((s.taken, s.returned, s.complete), (300, 0, false));
    assert_eq!(book.progress("f"), 300);
    let s = book.submit_fluid(&tasks, 2, 7, "f", "base:water", 300);
    assert_eq!((s.taken, s.returned, s.complete), (200, 100, true));
    assert_eq!(book.done_by("f"), Some(7));
    // 完成后再交、交错任务，都原样退回。
    assert_eq!(
        book.submit_fluid(&tasks, 3, 7, "f", "base:water", 10)
            .returned,
        10
    );
    assert_eq!(
        book.submit_fluid(&tasks, 4, 7, "nope", "base:water", 10)
            .returned,
        10
    );
    let e = entry("base:quest_submit_station");
    assert_eq!(e["kind"], "block");
    assert_eq!(e["fields"]["swallows_unrequested"], false);
    assert_eq!(e["fields"]["auto_check"], true);
}

#[test]
fn observe_station_counts_first_work_only_and_takes_nothing() {
    let mut st = ObserveStation::new("base:smelter");
    assert!(!st.on_machine_work("base:press"));
    assert!(st.on_machine_work("base:smelter"));
    assert!(!st.on_machine_work("base:smelter"));
    assert!(!st.takes_items());
    let e = entry("base:quest_observe_station");
    assert_eq!(e["kind"], "block");
    assert_eq!(e["fields"]["takes_items"], false);
}
