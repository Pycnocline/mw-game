//! 训练木桩的只读视图。

use crate::model::DummyView;
use mw_gear::tools_tool_material_traits_later::TrainingDummy;
use std::collections::BTreeMap;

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
