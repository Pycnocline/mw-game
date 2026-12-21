//! 奖杯底座与奖杯铭牌。

use crate::tools_trophies_later::book::{Award, Trophy};

/// 底座上显示的内容：奖杯、达成的游戏日与达成者。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlinthView {
    /// 奖杯种类。
    pub trophy: Trophy,
    /// 达成的游戏日。
    pub day: u64,
    /// 达成者。
    pub owner: String,
}

/// 奖杯底座：放置一座奖杯。
#[derive(Clone, Debug, Default)]
pub struct Plinth {
    shown: Option<Award>,
}

impl Plinth {
    /// 放上奖杯；底座上原有的奖杯被换下并返回。
    pub fn place(&mut self, award: Award) -> Option<Award> {
        self.shown.replace(award)
    }

    /// 取下奖杯。
    pub fn take(&mut self) -> Option<Award> {
        self.shown.take()
    }

    /// 底座显示：达成时间（游戏日）与达成者；空底座返回 `None`。
    pub fn view(&self) -> Option<PlinthView> {
        self.shown.as_ref().map(|a| PlinthView {
            trophy: a.trophy,
            day: a.day,
            owner: a.owner.clone(),
        })
    }
}

/// 铭牌显示：记录获得者与获得时间，联机时才显示所有者。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlaqueView {
    /// 获得的游戏日。
    pub day: u64,
    /// 获得者；单人游戏为 `None`。
    pub owner: Option<String>,
}

/// 铭牌上的内容：时间总会显示，所有者只在联机时显示。
pub fn plaque_view(award: &Award, multiplayer: bool) -> PlaqueView {
    PlaqueView {
        day: award.day,
        owner: multiplayer.then(|| award.owner.clone()),
    }
}
