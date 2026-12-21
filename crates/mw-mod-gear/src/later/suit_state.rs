//! 动力服后期组的状态与只读视图。

use mw_gear::tools_powered_suit_later::{
    slot_of, Medkit, PartStatus, PowerCell, SuitSlot, BATTERY_T2_CAPACITY, DRILL_T2_CAPACITY,
    SHIELD_CAPACITY, THRUSTER_CAPACITY,
};
use std::collections::BTreeMap;

/// 槽位顺序，也是充电的先后顺序（电池不充自己）。
pub(crate) const SLOTS: [SuitSlot; 4] = [
    SuitSlot::Battery,
    SuitSlot::Drill,
    SuitSlot::Thruster,
    SuitSlot::ShieldChest,
];

pub(crate) fn slot_index(s: SuitSlot) -> u8 {
    SLOTS.iter().position(|x| *x == s).unwrap_or(0) as u8
}

pub(crate) fn slot_key(i: u8) -> &'static str {
    ["battery", "drill", "thruster", "shield_chest"][usize::from(i).min(3)]
}

pub(crate) fn slot_name(i: u8) -> &'static str {
    ["背包电池", "电钻", "推进背带", "护盾胸甲"][usize::from(i).min(3)]
}

/// 登记册给出容量的部件；三、四级电池与电钻没有给，要由调用方传入。
pub(crate) fn known_capacity(id: &str) -> Option<u32> {
    match id {
        "base:suit_battery_t2" => Some(BATTERY_T2_CAPACITY),
        "base:suit_drill_t2" => Some(DRILL_T2_CAPACITY),
        "base:suit_thruster_t3" => Some(THRUSTER_CAPACITY),
        "base:suit_shield_chest_t4" => Some(SHIELD_CAPACITY),
        _ => None,
    }
}

/// 标识末尾的档位：`_t2` 为 2。
pub(crate) fn tier_of(id: &str) -> u8 {
    id.rsplit("_t")
        .next()
        .and_then(|t| t.parse().ok())
        .unwrap_or(0)
}

/// 装上的一个部件。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Fitted {
    pub id: String,
    pub enabled: bool,
    pub cell: PowerCell,
}

/// 本组的全部运行状态。
#[derive(Default)]
pub(crate) struct SuitLater {
    /// 按槽位下标。
    pub parts: BTreeMap<u8, Fitted>,
    pub relay: bool,
    pub hover_lock: bool,
    pub vials: u32,
    pub medkit: Medkit,
}

impl SuitLater {
    pub(crate) fn fit(&mut self, id: &str, capacity: u32) -> Result<u8, String> {
        let slot = slot_index(slot_of(id).ok_or("不是动力服部件")?);
        self.parts.insert(
            slot,
            Fitted {
                id: id.to_string(),
                enabled: true,
                cell: PowerCell::empty(capacity),
            },
        );
        Ok(slot)
    }

    pub(crate) fn status(&self) -> Vec<String> {
        let rows: Vec<PartStatus> = self
            .parts
            .iter()
            .map(|(&i, p)| PartStatus {
                name: slot_name(i).to_string(),
                enabled: p.enabled,
                cell: p.cell,
                is_shield: i == 3,
            })
            .collect();
        mw_gear::tools_powered_suit_later::status_lines(&rows, self.relay)
    }
}

/// 单个部件的只读视图。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SuitPartView {
    /// 槽位键名：`battery`、`drill`、`thruster`、`shield_chest`。
    pub slot: String,
    /// 物品标识。
    pub id: String,
    /// 开关。
    pub enabled: bool,
    /// 当前电量。
    pub charge: u32,
    /// 容量。
    pub capacity: u32,
}

/// 本组只读视图。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SuitLaterView {
    /// 已装部件，按槽位顺序。
    pub parts: Vec<SuitPartView>,
    /// 护盾中继是否连接。
    pub relay: bool,
    /// 悬停开关（定高）是否开启。
    pub hover_lock: bool,
    /// 背包里的急救药剂数。
    pub vials: u32,
    /// 急救注射器冷却结束的游戏毫秒。
    pub medkit_ready_at_ms: u64,
    /// 状态面板文本。
    pub status: Vec<String>,
}

pub(crate) fn view(s: &SuitLater) -> SuitLaterView {
    SuitLaterView {
        parts: s
            .parts
            .iter()
            .map(|(&i, p)| SuitPartView {
                slot: slot_key(i).into(),
                id: p.id.clone(),
                enabled: p.enabled,
                charge: p.cell.charge,
                capacity: p.cell.capacity,
            })
            .collect(),
        relay: s.relay,
        hover_lock: s.hover_lock,
        vials: s.vials,
        medkit_ready_at_ms: s.medkit.ready_at_ms(),
        status: s.status(),
    }
}
