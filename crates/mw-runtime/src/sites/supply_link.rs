//! 相邻站点之间的供料接口：一边报“缺什么”，一边报“有多少”，宿主负责搬。
//!
//! 站点之间互相看不见。宿主对每个 [`Needs`] 的站点查它六个邻格里 [`Supplies`] 的站点，
//! 先向供方发 `drain 种类 数量`，再向需方发 `fill 种类 数量`；两边各认这一条命令即可。
//!
//! 同样贴着的两座站点还能“动手”（[`Hands`]）：宿主按固定顺序找动手方六个邻格里登记为受动方的站点，
//! 把 [`Hand`] 翻成受动方的站点命令；受动方接受了，再向动手方发 `done`。受动方不接受时什么都不改，
//! 下次再试。

/// 缺料的站点视图。
pub trait Needs {
    /// 现在缺哪一种、缺多少；不缺为 `None`。
    fn need(&self) -> Option<(String, u32)>;
}

/// 能供料的站点视图。
pub trait Supplies {
    /// 某一种现在能给出多少。
    fn supply(&self, kind: &str) -> u32;
}

/// 要从管路取流体的站点视图。站点不碰管道和罐，宿主从贴着站点的流体入口里抽，
/// 再向站点发 `pour 种类 毫升`；站点认这一条命令即可。
pub trait Piped {
    /// 现在想要哪一种流体（不带命名空间的键）、几毫升；不要为 `None`。
    fn thirst(&self) -> Option<(&'static str, u32)>;
}

/// 动手方下一个要做的动作。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Hand {
    /// 把一件物品（不带 `base:`）放上去：受动方命令 `store 物品 1`。
    Put(String),
    /// 启动一个配方：受动方命令 `infuse 配方`。
    Start(String),
}

/// 会动手的站点视图。
pub trait Hands {
    /// 现在要做的动作；没有或还没到时候为 `None`。
    fn hand(&self) -> Option<Hand>;
}
