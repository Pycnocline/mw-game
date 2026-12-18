//! 观察任务清单及兑换表。
use mw_economy::{Goal, Quest, Reward};
pub(super) fn quests() -> &'static [Quest] {
    static Q: std::sync::OnceLock<Vec<Quest>> = std::sync::OnceLock::new();
    Q.get_or_init(|| {
        let data = [
            (
                "torch",
                Goal::Obtain("base:torch".into()),
                false,
                Reward::Bag(1),
            ),
            (
                "crusher",
                Goal::Place("base:crusher".into()),
                true,
                Reward::Coins(5),
            ),
            (
                "plates",
                Goal::Deliver {
                    item: "base:steel_plate".into(),
                    qty: 100,
                },
                true,
                Reward::Coins(5),
            ),
            (
                "assembly",
                Goal::Form("base:assembly_line".into()),
                true,
                Reward::Bag(2),
            ),
        ];
        data.into_iter()
            .map(|(id, goal, star, reward)| Quest {
                id: id.into(),
                chapter: "workshop".into(),
                goal,
                star,
                reward,
                optional: false,
            })
            .collect::<Vec<_>>()
    })
}
