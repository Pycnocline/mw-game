//! 工具、背包与照明系统的只读视图、事件与内部状态结构。

use mw_gear::Shape;
use mw_wear::{BagTier, Cell, Darkness, Dir, Lamp};

/// 单把工具发生使用磨损或修复后向同刻后续阶段发出的事件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToolEvent {
    /// 工具编号。
    pub tool_id: u32,
    /// 当前是否处于损坏不可挖掘状态。
    pub broken: bool,
    /// 当前剩余可用耐久度。
    pub remaining: u32,
}

/// 单把组装工具的只读视图。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToolView {
    /// 工具编号。
    pub id: u32,
    /// 工具刃部形状。
    pub shape: Shape,
    /// 挖掘硬度等级。
    pub hardness: u8,
    /// 挖掘效率。
    pub efficiency: u32,
    /// 最大耐久上限。
    pub durability: u32,
    /// 已累计磨损量。
    pub wear: u32,
    /// 是否已损坏。
    pub broken: bool,
    /// 加速改装件的效率加成百分比（同类取最高）。
    pub haste_percent: u32,
    /// 加固改装件的耐久加成百分比（同类取最高）。
    pub reinforce_percent: u32,
    /// 是否装有伐木改装件。
    pub timber: bool,
}

/// 单个扩展背包的只读视图。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BagView {
    /// 背包编号。
    pub id: u32,
    /// 背包材质等级。
    pub tier: BagTier,
    /// 总格位容量。
    pub capacity: usize,
    /// 当前非空槽位数。
    pub used_slots: usize,
    /// 包内物品总件数。
    pub item_total: u64,
}

/// 单个照明灯具的只读视图。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LampView {
    /// 灯具编号。
    pub id: u32,
    /// 灯具等级（`1` 普通提灯，`2` 泛光灯）。
    pub tier: u8,
    /// 当前开关状态。
    pub on: bool,
    /// 当前覆盖的有效受光格数。
    pub lit_count: usize,
    /// 累计功耗，单位整数能量。
    pub energy_used: u64,
}

/// 饰品栏的只读视图。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TrinketView {
    /// 已戴饰品的标识。
    pub worn: Vec<String>,
    /// 被同类更高数值覆盖、不生效的饰品标识。
    pub covered: Vec<String>,
    /// 各效果类生效的数值（同类只取最高），按效果类名升序。
    pub effects: Vec<(String, u32)>,
}

/// 训练木桩的只读视图。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DummyView {
    /// 木桩编号。
    pub id: u32,
    /// 最近一次伤害，没挨过打为 `None`。
    pub last_hit: Option<u32>,
    /// 快照时刻前 1 秒内的伤害总和。
    pub damage_per_second: u32,
    /// 累计伤害。
    pub total_damage: u64,
}

/// 工具、背包与照明系统可跨线程读取的只读快照。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GearSnapshot {
    /// 当前推进到的游戏毫秒。
    pub now_ms: u64,
    /// 当前夜间暗度档位。
    pub darkness: Darkness,
    /// 当前室外最低环境光等级。
    pub min_outdoors: u8,
    /// 当前洞穴最低环境光等级。
    pub min_caves: u8,
    /// 已登记工具总数。
    pub tool_count: usize,
    /// 已登记背包总数。
    pub bag_count: usize,
    /// 已登记灯具总数。
    pub lamp_count: usize,
    /// 全部灯具累计功耗总和。
    pub total_lamp_energy: u64,
    /// 全部工具视图，按编号升序。
    pub tools: Vec<ToolView>,
    /// 全部背包视图，按编号升序。
    pub bags: Vec<BagView>,
    /// 全部灯具视图，按编号升序。
    pub lamps: Vec<LampView>,
    /// 饰品栏当前状态。
    pub trinkets: TrinketView,
    /// 训练木桩，按编号升序。
    pub dummies: Vec<DummyView>,
    /// 后期各组的只读视图。
    pub later: crate::later::LaterView,
}

impl Default for GearSnapshot {
    fn default() -> Self {
        Self {
            now_ms: 0,
            darkness: Darkness::Standard,
            min_outdoors: 4,
            min_caves: 2,
            tool_count: 0,
            bag_count: 0,
            lamp_count: 0,
            total_lamp_energy: 0,
            tools: Vec::new(),
            bags: Vec::new(),
            lamps: Vec::new(),
            trinkets: TrinketView::default(),
            dummies: Vec::new(),
            later: Default::default(),
        }
    }
}

pub(crate) struct LampEntry {
    pub lamp: Lamp,
    pub origin: Cell,
    pub facing: Dir,
    pub on_ms: u64,
}
