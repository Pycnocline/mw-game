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
        if let Some(owner) = self.yields_to {
            return Some(Stall::Shared(owner));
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
            if self.rigs.switched_off() {
                return Some(Stall::SwitchedOff);
            }
            let lacking = self.rigs.lacking().into_iter().next();
            return Some(lacking.map_or(Stall::NoDevices, Stall::Module));
        }
        if self.line.groups().any(|(_, g)| g.busy() > 0) {
            return None;
        }
        let ids = || self.line.groups().map(|(id, _)| id);
        // 产物堵住会让前后几道一起停，先报它。
        if let Some(res) = ids().find_map(|id| self.line.blocked(id)) {
            return Some(Stall::Output(res));
        }
        let short: Vec<_> = ids().map(|id| self.line.short(id)).collect();
        if short.iter().any(Option::is_none) {
            // 料够、也放得下，下一刻就开工。
            return None;
        }
        // 厂里自己会产的料只是还没轮到，真正要玩家送来的是别的。
        let short: Vec<_> = short.into_iter().flatten().collect();
        let outside = short.iter().find(|&&res| !self.line.makes(res));
        outside.or(short.first()).copied().map(Stall::Input)
    }
}
