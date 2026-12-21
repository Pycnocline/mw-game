//! 饰品栏与训练木桩的只读视图。

use crate::model::{DummyView, TrinketView};
use mw_gear::tools_accessory_slots::{
    Loadout, CLASS_DIG, CLASS_FALL, CLASS_NIGHT, CLASS_PULL, CLASS_SPEED,
};
use mw_gear::tools_tool_material_traits_later::TrainingDummy;
use std::collections::BTreeMap;

/// 饰品栏视图：已戴、被覆盖和各效果类生效值。
pub(crate) fn view(l: &Loadout) -> TrinketView {
    let mut effects: Vec<(String, u32)> =
        [CLASS_DIG, CLASS_FALL, CLASS_NIGHT, CLASS_PULL, CLASS_SPEED]
            .iter()
            .filter_map(|c| l.effective(c).map(|v| ((*c).to_string(), v)))
            .collect();
    effects.sort();
    TrinketView {
        worn: l.worn().iter().map(|t| t.id.clone()).collect(),
        covered: l.covered(),
        effects,
    }
}

/// 木桩视图；每秒伤害按快照所在的游戏毫秒计。
pub(crate) fn dummies(m: &BTreeMap<u32, TrainingDummy>, now_ms: u64) -> Vec<DummyView> {
    m.iter()
        .map(|(&id, d)| DummyView {
            id,
            last_hit: d.last_hit(),
            damage_per_second: d
                .recent()
                .iter()
                .filter(|&&(t, _)| t <= now_ms && t + 1000 > now_ms)
                .map(|&(_, v)| v)
                .sum(),
            total_damage: d.total_damage(),
        })
        .collect()
}
