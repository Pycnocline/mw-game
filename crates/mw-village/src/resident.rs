//! 村民：行当决定卖什么收什么，岗位是给工厂预留的位置。

use serde::{Deserialize, Serialize};

/// 村民的行当。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Profession {
    /// 农人：收粮食和肉蛋，卖种子、树苗和熟食。
    Farmer,
    /// 石匠：收石料沙土，卖建筑件和灯。
    Mason,
    /// 铁匠：收煤和矿石，卖工具和低一代的金属。
    Smith,
    /// 行商：收生态特产，卖别处的特产。
    Peddler,
}

impl Profession {
    /// 全部行当，按固定顺序。
    pub const ALL: [Profession; 4] = [Self::Farmer, Self::Mason, Self::Smith, Self::Peddler];
}

/// 工厂里的村民岗位。加成由工厂一侧计算，村庄只记录谁在岗。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Post {
    /// 工程师。
    Engineer,
    /// 质检员。
    Inspector,
    /// 调度员。
    Dispatcher,
}

/// 一位村民。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Resident {
    /// 世界内唯一的编号。
    pub id: u64,
    /// 名字。
    pub name: String,
    /// 行当。
    pub profession: Profession,
    /// 受雇的工厂岗位；没受雇时为空。
    #[serde(default)]
    pub post: Option<Post>,
}
