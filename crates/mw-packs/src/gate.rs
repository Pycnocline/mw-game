//! 放置前置条件的汇总：团队研究和工业研究各管各的方块，宿主只认这一个类型。
//!
//! 工业研究只锁研究表里写了 `place.<物品名>` 解锁项的内容；现有内容一项都没写。
//! 信息时代起新增的机器要先研究时，在 `mw-research/data/research.txt` 对应节点的解锁项里加一条。

use mw_runtime::action::PlaceGate;

/// 团队研究的快照类型；没装魔法包时为空类型。
#[cfg(feature = "magic")]
pub type TeamView = mw_mod_magic::TeamResearch;
/// 团队研究的快照类型；没装魔法包时为空类型。
#[cfg(not(feature = "magic"))]
pub type TeamView = ();

/// 工业研究的快照类型；没装研究包时为空类型。
#[cfg(feature = "research")]
pub type LabView = mw_mod_research::ResearchSnapshot;
/// 工业研究的快照类型；没装研究包时为空类型。
#[cfg(not(feature = "research"))]
pub type LabView = ();

/// 拒绝放置时给玩家看的提示。
const LAB_LOCKED: &str = "需要先完成工业研究";

/// 当前的放置规则副本。宿主从站点宿主里取两份快照交给 `new`。
#[derive(Clone, Debug, Default)]
pub struct PlaceRules {
    #[cfg(feature = "magic")]
    team: Option<TeamView>,
    /// 工业研究还没解锁的物品名（不带命名空间）。
    locked: Vec<String>,
}

impl PlaceRules {
    /// 玩法包没装配或还没有快照时传 `None`，即该项不设限。
    pub fn new(team: Option<&TeamView>, lab: Option<&LabView>) -> Self {
        #[cfg(feature = "research")]
        let locked = lab.map_or_else(Vec::new, |lab| lab.locked_places.clone());
        #[cfg(not(feature = "research"))]
        let locked = {
            let _ = lab;
            Vec::new()
        };
        #[cfg(not(feature = "magic"))]
        let _ = team;
        Self {
            #[cfg(feature = "magic")]
            team: team.cloned(),
            locked,
        }
    }
}

impl PlaceGate for PlaceRules {
    fn blocked(&self, player: u64, item: &str) -> Option<&'static str> {
        #[cfg(feature = "magic")]
        if let Some(why) = self.team.as_ref().and_then(|t| t.blocked(player, item)) {
            return Some(why);
        }
        #[cfg(not(feature = "magic"))]
        let _ = player;
        let short = item.strip_prefix("base:").unwrap_or(item);
        self.locked.iter().any(|l| l == short).then_some(LAB_LOCKED)
    }
}
