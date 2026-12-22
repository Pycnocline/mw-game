//! 停工原因：按玩家该先解决什么的顺序只报一条。

use crate::hall::Hall;
use crate::view::Stall;

impl Hall {
    /// 现在卡在哪。
    pub fn stall(&self, checking: bool) -> Option<Stall> {
        let Some(assessment) = self.assessment.as_ref().filter(|_| self.formed.is_some()) else {
            return Some(match checking || self.formed.is_some() {
                true => Stall::Checking,
                false => Stall::Open,
            });
        };
        if checking {
            return Some(Stall::Checking);
        }
        if !assessment.missing.is_empty() {
            return Some(Stall::Conditions);
        }
        if self.power.is_some_and(|p| p < self.demand()) {
            return Some(Stall::Power);
        }
        if self.air.percent() < self.required {
            return Some(match self.open_doors.is_empty() {
                true => Stall::Dirty,
                false => Stall::DoorOpen,
            });
        }
        if self.line.groups().next().is_none() {
            return Some(Stall::NoDevices);
        }
        if self.line.groups().any(|(_, g)| g.busy() > 0) {
            return None;
        }
        let short: Vec<_> = self
            .line
            .groups()
            .map(|(id, _)| self.line.short(id))
            .collect();
        // 有一组料够却没开工，就是产物没处放。
        match short.iter().any(Option::is_none) {
            true => Some(Stall::Output),
            false => short.into_iter().flatten().next().map(Stall::Input),
        }
    }
}
