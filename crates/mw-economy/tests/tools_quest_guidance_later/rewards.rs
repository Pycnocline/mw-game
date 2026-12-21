//! 前置关系、奖励类型、队伍共享、一键领取与恢复。

use crate::common::*;
use mw_economy::tools_quest_guidance_later::*;
use mw_economy::{DataError, Reward};

#[test]
fn optional_tasks_do_not_block_and_prereqs_support_any_and_all() {
    let a = task("a", LaterGoal::Checkbox);
    let b = task(
        "b",
        LaterGoal::Hunt {
            mob: "m".into(),
            qty: 1,
        },
    );
    let mut opt = task("opt", LaterGoal::Checkbox);
    opt.optional = true;
    let mut all = task("all", LaterGoal::Interact { target: "x".into() });
    all.prereq = pre(PrereqMode::All, &["a", "b"]);
    let mut any = task("any", LaterGoal::Interact { target: "y".into() });
    any.prereq = pre(PrereqMode::Any, &["a", "b"]);
    let mut after_opt = task("after_opt", LaterGoal::Interact { target: "z".into() });
    after_opt.prereq = pre(PrereqMode::All, &["opt"]);
    let tasks = [a, b, opt, all, any, after_opt];
    let mut book = TaskBoard::default();
    // 开局：可选任务没做，后续任务仍不被拦；全部/任一前置未满足时被拦。
    assert!(book.unlocked(&tasks, &tasks[5]));
    assert!(!book.unlocked(&tasks, &tasks[3]) && !book.unlocked(&tasks, &tasks[4]));
    assert!(book
        .apply(&tasks, 1, 1, &LaterEvent::Used("x".into()))
        .is_empty());
    assert_eq!(book.progress("all"), 0);
    // 只做 a：任一满足，全部不满足。
    book.apply(&tasks, 2, 1, &LaterEvent::Confirmed);
    assert!(book.unlocked(&tasks, &tasks[4]) && !book.unlocked(&tasks, &tasks[3]));
    // 再做 b：全部满足。
    book.apply(&tasks, 3, 1, &killed("m"));
    assert!(book.unlocked(&tasks, &tasks[3]));
    assert_eq!(
        book.apply(&tasks, 4, 1, &LaterEvent::Used("x".into())),
        ["all"]
    );
    // 指南页读取到的先后关系。
    assert_eq!(
        prereq_edges(&tasks),
        [
            ("a".to_string(), "all".to_string(), PrereqMode::All),
            ("b".to_string(), "all".to_string(), PrereqMode::All),
            ("a".to_string(), "any".to_string(), PrereqMode::Any),
            ("b".to_string(), "any".to_string(), PrereqMode::Any),
            ("opt".to_string(), "after_opt".to_string(), PrereqMode::All),
        ]
    );
    assert!(check_prereqs(&tasks).is_empty());
    let e = entry("base:quest_optional");
    assert_eq!(e["fields"]["blocks_followers"], false);
}

#[test]
fn prereq_data_checks_catch_unknown_and_cycles() {
    let mut x = task("x", LaterGoal::Checkbox);
    let mut y = task("y", LaterGoal::Checkbox);
    x.prereq = pre(PrereqMode::All, &["y"]);
    y.prereq = pre(PrereqMode::Any, &["x"]);
    let errs: Vec<DataError> = check_prereqs(&[x.clone(), y]);
    assert_eq!(errs.len(), 2);
    assert!(errs.iter().all(|e| e.0.contains("成环")));
    x.prereq = pre(PrereqMode::All, &["ghost"]);
    assert_eq!(check_prereqs(&[x.clone()]).len(), 1);
    x.prereq = pre(PrereqMode::All, &["x"]);
    assert_eq!(check_prereqs(&[x]).len(), 1);
    let dup = [
        task("d", LaterGoal::Checkbox),
        task("d", LaterGoal::Checkbox),
    ];
    assert_eq!(check_prereqs(&dup).len(), 1);
}

#[test]
fn choice_and_unlock_rewards_and_party_share() {
    let mut pick = task("pick", LaterGoal::Checkbox);
    pick.reward = LaterReward::Choice(vec![
        vec![("base:plate".into(), 4)],
        vec![("base:gear".into(), 2), ("base:wire".into(), 1)],
    ]);
    let mut unlock = task("unlock", LaterGoal::Checkbox);
    unlock.reward = LaterReward::Unlock("base:recipe_x".into());
    let mut each = task("each", LaterGoal::Checkbox);
    each.share = ShareMode::PerMember;
    let tasks = [pick, unlock, each];
    let mut book = TaskBoard::default();
    assert_eq!(
        book.claim(&tasks, "pick", 1, Some(0)),
        Err(LaterClaimError::NotDone)
    );
    book.apply(&tasks, 1, 1, &LaterEvent::Confirmed);
    assert_eq!(
        book.claim(&tasks, "pick", 1, None),
        Err(LaterClaimError::NeedChoice)
    );
    assert_eq!(
        book.claim(&tasks, "pick", 1, Some(2)),
        Err(LaterClaimError::BadChoice)
    );
    assert_eq!(
        book.claim(&tasks, "pick", 1, Some(1)),
        Ok(Payout::Items(vec![
            ("base:gear".into(), 2),
            ("base:wire".into(), 1)
        ]))
    );
    // 全队一份：队友 2 再领取也算已领取。
    assert_eq!(
        book.claim(&tasks, "pick", 2, Some(0)),
        Err(LaterClaimError::AlreadyClaimed)
    );
    assert_eq!(
        book.claim(&tasks, "unlock", 2, None),
        Ok(Payout::Unlock("base:recipe_x".into()))
    );
    // 每人一份：1 与 2 各领一次，各自不能重复。
    assert!(book.claim(&tasks, "each", 1, None).is_ok());
    assert!(book.claim(&tasks, "each", 2, None).is_ok());
    assert_eq!(
        book.claim(&tasks, "each", 1, None),
        Err(LaterClaimError::AlreadyClaimed)
    );
    assert!(book.is_claimed(&tasks[2], 2) && !book.is_claimed(&tasks[2], 3));
    assert_eq!(entry("base:quest_reward_choice")["fields"]["pick"], 1);
    assert_eq!(
        entry("base:quest_reward_unlock")["fields"]["unlocks"],
        "recipe"
    );
    let s = entry("base:quest_party_share");
    assert_eq!(
        (
            s["fields"]["default"].as_str(),
            s["fields"]["option"].as_str()
        ),
        (Some("once"), Some("per_member"))
    );
}

#[test]
fn claim_all_skips_choices_and_recover_marks_claimed() {
    let mut pick = task("pick", LaterGoal::Checkbox);
    pick.reward = LaterReward::Choice(vec![vec![("base:plate".into(), 1)]]);
    let plain = task("plain", LaterGoal::Interact { target: "x".into() });
    let todo = task(
        "todo",
        LaterGoal::Hunt {
            mob: "m".into(),
            qty: 1,
        },
    );
    let tasks = [pick, plain, todo];
    let mut book = TaskBoard::default();
    book.apply(&tasks, 1, 1, &LaterEvent::Confirmed);
    book.apply(&tasks, 2, 1, &LaterEvent::Used("x".into()));
    let out = book.claim_all(&tasks, 1);
    assert_eq!(
        out.paid,
        [("plain".to_string(), Payout::Plain(Reward::Coins(1)))]
    );
    assert_eq!(out.needs_choice, ["pick"]);
    // 再领一次：已领的不重复，待选的仍待选。
    let again = book.claim_all(&tasks, 1);
    assert!(again.paid.is_empty() && again.needs_choice == ["pick"]);
    assert!(book.claim(&tasks, "pick", 1, Some(0)).is_ok());
    assert!(book.claim_all(&tasks, 1).needs_choice.is_empty());
    assert!(entry("base:ui_quest_claim_all")["fields"]["choice_prompt_first"] == true);

    // 自己的存档读不出：从队友账本恢复已完成项，奖励记为已领取，未完成的不恢复。
    let rec = TaskBoard::recover(&tasks, 9, &[&book]);
    assert_eq!(rec.done_by("pick"), Some(1));
    assert_eq!(rec.done_by("plain"), Some(1));
    assert_eq!(rec.done_by("todo"), None);
    assert!(rec.is_claimed(&tasks[0], 9) && rec.is_claimed(&tasks[1], 9));
    let mut rec = rec;
    assert!(rec.claim_all(&tasks, 9).paid.is_empty());
    assert_eq!(
        rec.claim(&tasks, "plain", 9, None),
        Err(LaterClaimError::AlreadyClaimed)
    );
    assert!(entry("base:ui_quest_recover")["fields"]["mark_claimed"] == true);
}
