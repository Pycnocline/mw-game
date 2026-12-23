//! 宿主与工程单位之间的接口。

use crate::plan::Task;
use mw_coord::Coord;

/// 停工原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stall {
    /// 工程仓里没有要填的材料。
    NoMaterial,
    /// 工程仓放不下挖出的东西。
    DepotFull,
}

/// 宿主做完一格的回答。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// 做完了。
    Done,
    /// 这一格不该动（已经是目标状态、受保护等）。
    Skip,
    /// 区块没载入，排到队尾。
    Unloaded,
    /// 停工，任务留在队首。
    Stall(Stall),
}

/// 一趟成批运料：先回工程仓装货，再飞到 `at` 卸下。货物本身由宿主记账。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Haul {
    /// 宿主给这批货的编号。
    pub id: u64,
    /// 卸货地点。
    pub at: [Coord; 3],
}

/// 宿主的施工接口。
pub trait Site {
    /// 现在就改这一格。
    fn work(&mut self, task: Task) -> Outcome;

    /// 待命中的空闲飞行机来领货。`carried` 是已经在运的编号。
    fn haul(&mut self, _carried: &[u64]) -> Result<Option<Haul>, Stall> {
        Ok(None)
    }

    /// 货运到了。
    fn deliver(&mut self, _id: u64) {}

    /// 工程车能不能停在这一格（脚下实、车身空）。默认没有地面，工程车不出动。
    fn standable(&self, _cell: [Coord; 3]) -> bool {
        false
    }
}
