//! 站点与电网之间的接口：站点只报“要多少电”，宿主按电网分配结果用 `power 0|1` 喂回。
//!
//! 站点不碰电网。视图实现 [`Powered`]，宿主贴着站点找线缆节点申请功率；分足发 `power 1`，
//! 不足或没贴线缆发 `power 0`。开新一批工作前站点应先把自己记成没电，等宿主喂过才前进。

/// 需要从电网取电的站点视图。
pub trait Powered {
    /// 现在每秒要的能量；不需要电时为 0。
    fn demand_per_s(&self) -> u64;
    /// 上次喂入的供电状态。
    fn powered(&self) -> bool;
}

/// 给电网供能的站点视图。站点不碰电网：宿主按 [`Generates::offer_mu`] 给它开一个燃料型电源，
/// 电网用掉多少，就用站点命令 `burned 毫单位` 告诉它。储备与燃料只记在站点里。
pub trait Generates {
    /// 现在还能交给电网的能量（毫单位），含储备与没烧的燃料。
    fn offer_mu(&self) -> u64;
    /// 这台现在的最大功率（单位/秒）；0 表示没有电源端子。
    fn max_output(&self) -> u64;
    /// 间距分组：同组的两台相距 [`CROWD_RADIUS`] 格内时各减半；`None` 不受限。
    fn crowd(&self) -> Option<&'static str>;
}

/// 同组发电站点互相影响的距离（三轴中最大的格差）。
pub const CROWD_RADIUS: i32 = 3;
