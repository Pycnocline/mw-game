use mw_economy::*;
use std::collections::BTreeSet;

fn quest(id: &str, goal: Goal) -> Quest {
    Quest {
        id: id.into(),
        chapter: "g0".into(),
        goal,
        star: false,
        reward: Reward::Coins(REWARD_NORMAL),
        optional: false,
    }
}

#[test]
fn placement_and_claim_are_once_per_team() {
    let q = [quest("build", Goal::Place("base:crusher".into()))];
    let ev = Event::Placed("base:crusher".into());
    let mut b = Book::default();
    assert_eq!(b.claim(&q, "build"), Err(ClaimError::NotDone));
    assert_eq!(b.apply(&q, 1, 11, &ev), ["build"]);
    assert!(b.apply(&q, 1, 12, &ev).is_empty());
    let mut saved = Book::decode(&b.encode()).unwrap();
    for book in [&mut b, &mut saved] {
        assert!(book.apply(&q, 2, 12, &ev).is_empty());
        assert_eq!(book.team_done("build"), Some(11));
        assert_eq!(book.claim(&q, "build"), Ok(Reward::Coins(1)));
        assert_eq!(
            Book::decode(&book.encode()).unwrap().claim(&q, "build"),
            Err(ClaimError::AlreadyClaimed)
        );
    }
    assert_eq!(b, saved);
}

#[test]
fn cancelled_orders_and_batched_replay() {
    let q = [
        quest(
            "plates",
            Goal::Deliver {
                item: "steel_plate".into(),
                qty: 100,
            },
        ),
        quest("arrival", Goal::Reach("shore".into())),
        quest("light", Goal::Obtain("torch".into())),
    ];
    let delivery = |qty| Event::Delivered {
        item: "steel_plate".into(),
        qty,
    };
    let events = [
        (18, 2, delivery(60)),
        (19, 2, Event::OrderCancelled),
        (18, 2, delivery(60)),
        (20, 3, Event::Reached("shore".into())),
        (21, 8, delivery(40)),
        (22, 9, Event::Obtained("torch".into())),
    ];
    let mut b = Book::default();
    assert_eq!(b.apply_all(&q, &events), ["arrival", "plates", "light"]);
    assert_eq!(b.team_done("plates"), Some(8));
    for n in 1..=events.len() {
        let mut saved = Book::default();
        for chunk in events.chunks(n) {
            saved.apply_all(&q, chunk);
            if chunk.last().unwrap().0 == 19 {
                assert_eq!(saved.progress("plates"), 60);
            }
            saved = Book::decode(&saved.encode()).unwrap();
        }
        assert_eq!(saved, b);
    }
    assert!(b.apply_all(&q, &events).is_empty());
}

#[test]
fn firsts_and_chapter_limits() {
    let required = BTreeSet::from(["circuit".to_string()]);
    let mut q = quest("first_plate", Goal::Place("press".into()));
    q.reward = Reward::Items(vec![("circuit".into(), 1)]);
    let error = check_rewards(&[q.clone()], &required);
    assert!(error[0].0.contains("first_plate") && error[0].0.contains("circuit"));
    q.reward = Reward::Items(vec![("pouch".into(), 1)]);
    let mut star = quest("start", Goal::Reach("mine".into()));
    star.star = true;
    star.reward = Reward::Coins(5);
    assert!(check_rewards(&[q, star.clone()], &required).is_empty());
    let mut b = Book::default();
    let quests = [star];
    b.apply(&quests, 1, 2, &Event::Reached("mine".into()));
    assert_eq!(b.claim(&quests, "start"), Ok(Reward::Coins(5)));
    for n in [9, 10, 25, 26] {
        let mut quests: Vec<_> = (0..n)
            .map(|id| quest(&id.to_string(), Goal::Obtain(id.to_string())))
            .collect();
        quests.push(Quest {
            chapter: "side".into(),
            optional: true,
            ..quest("side", Goal::Reach("sea".into()))
        });
        assert_eq!(
            check_chapters(&quests, &["g0"]).is_empty(),
            matches!(n, 10 | 25)
        );
    }
}

#[test]
fn milestone_and_quest_share_notice() {
    let mut n = NoticeQueue::default();
    let mut t = Trophies::default();
    let mut b = Book::default();
    let quests = [quest("mill", Goal::Form("windmill".into()))];
    let award = t.milestone("structure", 17, 3, 4).unwrap();
    assert!(n.push(17, &award.id));
    let completed = b.apply(&quests, 17, 4, &Event::Formed("windmill".into()));
    assert_eq!(completed, ["mill"]);
    assert!(!n.push(17, &completed[0]));
    assert_eq!(n.pop(), Some((17, "structure".into())));
    let mut n = NoticeQueue::decode(&n.encode()).unwrap();
    assert!(!n.push(17, "again"));
    assert!(n.pop().is_none());
    let mut t = Trophies::decode(&t.encode()).unwrap();
    assert_eq!(t.award("structure"), Some(&award));
    assert_eq!(t.milestone("structure", 18, 4, 5), None);
    assert!(t.finish_phase(1, 3, 4).is_empty());
}

#[test]
fn challenges_require_enrollment_and_new_phase_to_retry() {
    let mut t = Trophies::new([
        ("power".into(), Challenge::LowEnergy { limit: 5000 }),
        (
            "manual".into(),
            Challenge::NoTool {
                tool: "builder".into(),
            },
        ),
    ]);
    assert!(t.finish_phase(0, 2, 3).is_empty());
    assert!(t.enroll("power", 1));
    assert!(!t.enroll("power", 1));
    assert!(t.enroll("manual", 1));
    assert!(t.on_energy(1, 5000).is_empty());
    let mut saved = Trophies::decode(&t.encode()).unwrap();
    for state in [&mut t, &mut saved] {
        assert_eq!(
            state.on_energy(1, 1),
            [ChallengeEvent::Failed {
                id: "power".into(),
                phase: 1
            }]
        );
        assert!(state.on_energy(1, 5001).is_empty());
        assert!(!state.enroll("power", 1));
        assert!(state.on_tool(1, "hoe").is_empty());
        assert_eq!(state.on_tool(1, "builder").len(), 1);
        assert!(state.finish_phase(1, 3, 4).is_empty());
        assert!(state.enroll("power", 2));
        assert!(state.on_energy(2, 5000).is_empty());
        let awards = state.finish_phase(2, 6, 4);
        assert_eq!(
            awards,
            [Award {
                id: "power".into(),
                player: 4,
                day: 6,
                event_id: None
            }]
        );
        assert!(!state.enroll("power", 3));
        assert!(state.finish_phase(2, 7, 4).is_empty());
    }
    assert_eq!(saved, t);
}
