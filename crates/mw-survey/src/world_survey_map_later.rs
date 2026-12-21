//! 勘测图内容组后期条目（world-survey-map-later）：探岩杆探测、勘测路标、图层筛选、采空标记、
//! 图层清除、首台矿根钻机连续运转计时与外域露头档位。全程整数，只用调用方传入的游戏毫秒。
use crate::{Layer, SiteKey, SiteKind};
use std::collections::BTreeSet;

/// 探岩杆探测的最大距离（格）。
pub const PROBE_RANGE: u8 = 3;
/// 首台矿根钻机奖杯要求的连续运转时长（毫秒）：10 分钟。
pub const DRILL_TROPHY_MS: u64 = 600_000;

/// 探岩杆点击方向上一格的内容。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Probe {
    /// 普通岩块。
    Solid,
    /// 水。
    Water,
    /// 空洞。
    Void,
    /// 矿体。
    Ore,
}

/// 探岩杆沿点击方向逐格读取 `PROBE_RANGE` 格内的内容，返回第一个非普通岩块的提示和距离（从 1 起）。
/// 只读，不写入知识等级。
pub fn probe_rod(cells: &[Probe]) -> Option<(Probe, u8)> {
    cells
        .iter()
        .take(usize::from(PROBE_RANGE))
        .enumerate()
        .find(|(_, c)| **c != Probe::Solid)
        .map(|(i, c)| (*c, i as u8 + 1))
}

/// 勘测路标：对矿床、流体田或遗迹的显示开关。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Waypoints(BTreeSet<SiteKey>);

impl Waypoints {
    /// 再次点击切换显示；返回切换后是否显示。不触碰任何图层的知识等级。
    pub fn toggle(&mut self, k: SiteKey) -> bool {
        if !self.0.remove(&k) {
            self.0.insert(k);
            return true;
        }
        false
    }
    /// 是否显示该处路标。
    pub fn shown(&self, k: &SiteKey) -> bool {
        self.0.contains(k)
    }
    /// 随图层合并：取并集。
    pub fn merge(&mut self, other: &Waypoints) {
        self.0.extend(other.0.iter().copied());
    }
    /// 路标数量。
    pub fn len(&self) -> usize {
        self.0.len()
    }
    /// 是否没有路标。
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// 图层筛选面板的选择：只存在本机界面，不进共享状态。种类名为矿种或流体种类标识。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Filter(BTreeSet<String>);

/// 筛选后的显示强度。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Emphasis {
    /// 高亮。
    Highlight,
    /// 淡化。
    Dim,
    /// 没有选择任何种类时全部正常显示。
    Normal,
}

impl Filter {
    /// 切换一个种类的选中状态（可同时选几种）。
    pub fn toggle(&mut self, species: &str) {
        if !self.0.remove(species) {
            self.0.insert(species.to_owned());
        }
    }
    /// 按场地的种类给出显示强度。
    pub fn emphasis(&self, species: &str) -> Emphasis {
        if self.0.is_empty() {
            Emphasis::Normal
        } else if self.0.contains(species) {
            Emphasis::Highlight
        } else {
            Emphasis::Dim
        }
    }
}

/// 采空标记：剩余块数读到 0 自动标记并淡化，玩家可手动取消。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DepletedMarks {
    cancelled: BTreeSet<SiteKey>,
}

impl DepletedMarks {
    /// 该矿床当前是否显示为已采空：图层读数为 0 且未被手动取消。
    pub fn marked(&self, layer: &Layer, k: &SiteKey) -> bool {
        k.kind == SiteKind::Deposit && layer.depleted(k) && !self.cancelled.contains(k)
    }
    /// 手动取消标记。
    pub fn cancel(&mut self, k: SiteKey) {
        self.cancelled.insert(k);
    }
    /// 读数重新大于 0（例如新读数）时清除取消记录，下次再采空会重新自动标记。
    pub fn refresh(&mut self, layer: &Layer) {
        self.cancelled.retain(|k| layer.depleted(k));
    }
}

/// 图层清除的结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResetOutcome {
    /// 未二次确认，什么都没改。
    NeedsConfirm,
    /// 已清除自己的图层；队伍已合并的部分不受影响，`team_kept` 为仍保留的队伍场地数，用于明确提示。
    Cleared {
        /// 被清除的个人场地数。
        removed: usize,
        /// 队伍层里仍保留的场地数。
        team_kept: usize,
    },
}

/// 清除自己的勘测图层并重新开始；必须二次确认，队伍层原样保留。
pub fn reset_layer(personal: &mut Layer, team: &Layer, confirmed: bool) -> ResetOutcome {
    if !confirmed {
        return ResetOutcome::NeedsConfirm;
    }
    let removed = personal.entries.len();
    personal.entries.clear();
    ResetOutcome::Cleared {
        removed,
        team_kept: team.entries.len(),
    }
}

/// 矿根钻机连续运转计时：任何一次停机都归零重计。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DrillRun {
    since_ms: Option<u64>,
}

impl DrillRun {
    /// 记录某一刻钻机的运转状态；返回此刻是否已连续运转满 10 分钟。
    pub fn observe(&mut self, running: bool, now_ms: u64) -> bool {
        if !running {
            self.since_ms = None;
            return false;
        }
        let since = *self.since_ms.get_or_insert(now_ms);
        now_ms.saturating_sub(since) >= DRILL_TROPHY_MS
    }
}

/// 外域露头的档位（1 至 4）；未知标识返回 `None`。档位按暂定映射：钛 1、钨 2、铱 3、礁晶与礁渣 4。
pub fn outcrop_tier(id: &str) -> Option<u8> {
    match id {
        "base:outcrop_titanium" => Some(1),
        "base:outcrop_tungsten" => Some(2),
        "base:outcrop_iridium" => Some(3),
        "base:outcrop_reef_crystal" | "base:outcrop_reef_slag" => Some(4),
        _ => None,
    }
}
