//! 生物设备的运行读数。
use mw_genome::Genome;
use mw_husbandry::Trough;
use std::collections::BTreeMap;

/// 生物设备运行读数。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HusbandrySnapshot {
    /// 未消耗的饲料。
    pub feed: Trough,
    /// 当前家畜的稳定标识。
    pub adult: Option<String>,
    /// 剩余培养基微份。
    pub medium: u32,
    /// 模拟舱累计用能，毫单位。
    pub energy: u64,
    /// 已支付周期的有效进度，毫秒。
    pub progress: u64,
    /// 站点是否工业蜂场；不经站点宿主时恒为否。
    pub industrial: bool,
    /// 木蜂箱里还没失效的蜂框物品标识。
    pub frames: Vec<String>,
    /// 蜂王剩余周期数。
    pub life: u32,
    /// 可用于下一代的遗传记录，按出生顺序，true 表示母蜂。
    pub offspring: Vec<(bool, Genome)>,
    /// 产物列表。
    pub outputs: BTreeMap<String, u32>,
    /// 已扣除库存与预留的可用空间。
    pub free: u32,
    /// 下一批家畜产物的时刻，缺饲料或空间时为空。
    pub pen_due: Option<u64>,
    /// 模拟舱是否因供电、培养基或空间暂停。
    pub pod_stalled: bool,
    /// 工业蜂场读数。
    pub apiary: crate::ApiaryReadout,
}
