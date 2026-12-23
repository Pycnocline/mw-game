//! 设备现在在不在干活、为什么停着。只读口和设备的公开状态，不参与运转，也不进存档。

use crate::client::Plant;
use crate::device::Ids;
use crate::site::PowerPlantSite;
use mw_structure::power_plants::PlantPart;
use mw_world::BlockPos;

/// 一座发电设备停着的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Stall {
    /// 没有燃料。
    NoFuel,
    /// 没有水。
    NoWater,
    /// 没有蒸汽进来。
    NoSteam,
    /// 没装叶轮，或叶轮磨光了。
    NoRotor,
    /// 没有冷却液。
    NoCoolant,
    /// 蒸汽送不出去，自动停堆。
    SteamBlocked,
    /// 冷凝水送不出去。
    CondensateBlocked,
    /// 出料口或废液口满了。
    OutputBlocked,
    /// 玩家把功率或进汽阀关到了零。
    TurnedOff,
    /// 发的电没人用，缓冲满了。
    PowerUnused,
    /// 缺一种部件。
    MissingPart(PlantPart),
}

/// 一座发电设备的现状。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlantStatus {
    /// 在干活。
    Running,
    /// 停着；说不出原因时为 `None`。
    Idle(Option<Stall>),
}

impl Plant {
    pub(crate) fn status(&self, ids: &Ids) -> PlantStatus {
        // 发电设备边进料边发电，罐子常常刚好用空，所以还在出电就不算停。
        if let Some(part) = self.kind.missing(&self.ports) {
            return PlantStatus::Idle(Some(Stall::MissingPart(part)));
        }
        if self.last_ms < self.generating_until {
            return PlantStatus::Running;
        }
        match self.device.stall(&self.ports, ids) {
            Some(why) => PlantStatus::Idle(Some(why)),
            None if self.full => PlantStatus::Idle(Some(Stall::PowerUnused)),
            None if self.active => PlantStatus::Running,
            None => PlantStatus::Idle(None),
        }
    }
}

impl PowerPlantSite {
    /// 某个控制器位置的设备现状；那里没有成形的设备为 `None`。
    pub fn status(&self, pos: BlockPos) -> Option<PlantStatus> {
        let rows = self.plants.rows.read().unwrap_or_else(|e| e.into_inner());
        Some(rows.get(&pos)?.status(&self.plants.ids))
    }
}
