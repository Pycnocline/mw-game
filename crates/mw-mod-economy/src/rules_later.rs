//! 后期任务清单与观察台默认配置。数量与奖励均为暂定值，来自规则模块的枚举与常量。
use mw_economy::tools_quest_guidance_later::{
    LaterGoal, LaterReward, LaterTask, Prereq, PrereqMode, ShareMode,
};
use mw_economy::Reward;

fn task(id: &str, goal: LaterGoal, reward: LaterReward) -> LaterTask {
    LaterTask {
        id: id.into(),
        goal,
        optional: false,
        prereq: None,
        reward,
        share: ShareMode::Once,
    }
}

fn after(mode: PrereqMode, ids: &[&str]) -> Option<Prereq> {
    Some(Prereq {
        mode,
        ids: ids.iter().map(|s| s.to_string()).collect(),
    })
}

/// 后期任务：击败、挖掘、液体、驯服、交互与自报各一，含前置、可选、任选一、解锁与每人一份。
pub(crate) fn later_tasks() -> &'static [LaterTask] {
    static T: std::sync::OnceLock<Vec<LaterTask>> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        let hunt = LaterGoal::Hunt {
            mob: "base:wolf".into(),
            qty: 3,
        };
        let dig = LaterGoal::Break {
            block: "base:ore_iron".into(),
            qty: 5,
        };
        let fluid = LaterGoal::Fluid {
            fluid: "base:water".into(),
            amount: 1000,
        };
        let tame = LaterGoal::Tame {
            mob: "base:horse".into(),
        };
        let lever = LaterGoal::Interact {
            target: "base:lever".into(),
        };
        let mut dig = task(
            "later_dig",
            dig,
            LaterReward::Choice(vec![vec![("torch".into(), 2)], vec![("coal".into(), 4)]]),
        );
        dig.prereq = after(PrereqMode::All, &["later_hunt"]);
        dig.share = ShareMode::PerMember;
        let mut lever = task(
            "later_lever",
            lever,
            LaterReward::Plain(Reward::Items(vec![("pouch".into(), 1)])),
        );
        lever.optional = true;
        let mut note = task(
            "later_note",
            LaterGoal::Checkbox,
            LaterReward::Plain(Reward::Coins(1)),
        );
        note.prereq = after(PrereqMode::Any, &["later_tame", "later_fluid"]);
        vec![
            task("later_hunt", hunt, LaterReward::Plain(Reward::Coins(3))),
            dig,
            task("later_fluid", fluid, LaterReward::Plain(Reward::Bag(3))),
            task(
                "later_tame",
                tame,
                LaterReward::Unlock("base:recipe_saddle".into()),
            ),
            lever,
            note,
        ]
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn task_data_is_consistent() {
        let t = super::later_tasks();
        assert!(mw_economy::tools_quest_guidance_later::check_prereqs(t).is_empty());
        assert_eq!(t.len(), 6);
    }
}
