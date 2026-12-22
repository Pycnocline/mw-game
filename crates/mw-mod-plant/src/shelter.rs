//! 给需要厂房条件的大型设备回答：它在不在一间合格的厂房里。

use mw_enclosure::Verdict;
use mw_world::BlockPos;

use crate::site::{checking, PlantSite};

impl PlantSite {
    /// `terminal` 处的终端管哪种厂房，值是 `Catalog::halls` 的下标；那里没有终端为 `None`。
    pub fn kind(&self, terminal: BlockPos) -> Option<usize> {
        self.halls.get(&terminal).map(|h| h.kind)
    }

    /// `pos` 在不在名为 `hall_type` 的厂房里，并且这间厂房成形、条件齐全。嵌套时哪一层合格都算。
    /// 这类厂房里还有没检测完的、一时说不准时返回 `None`，由调用方沿用上次的结论。
    pub fn qualifies(&self, pos: BlockPos, hall_type: &str) -> Option<bool> {
        let mut unsure = false;
        for hall in self.halls.values() {
            let kind = self.catalog.halls.get(hall.kind);
            if kind.is_none_or(|k| k.name != hall_type) {
                continue;
            }
            // 还没成形过又有区块没载入（刚读档、玩家才走近）时，也要等区块到齐才有结论。
            let away = matches!(
                self.rooms.get(hall.room).and_then(|r| r.verdict()),
                Some(Verdict::Unloaded(_))
            );
            if checking(&self.rooms, hall) || (hall.formed.is_none() && away) {
                unsure = true;
                continue;
            }
            let inside = hall
                .formed
                .as_ref()
                .is_some_and(|f| f.interior.contains(pos));
            let complete = hall
                .assessment
                .as_ref()
                .is_some_and(|a| a.missing.is_empty());
            if inside && complete {
                return Some(true);
            }
        }
        (!unsure).then_some(false)
    }
}
