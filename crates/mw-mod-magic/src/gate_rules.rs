//! 团队研究作为放置前置条件：解锁表里的方块，研究完成前放不下去。
//!
//! 研究项的中文名是暂定的，只用于提示语。

use crate::gates::required_research;
use crate::TeamResearch;
use mw_runtime::action::PlaceGate;

/// （研究项，拒绝时给玩家看的提示）。
const MESSAGES: &[(&str, &str)] = &[
    ("base:research_alloy", "需要先完成研究：合金"),
    ("base:research_area_adv", "需要先完成研究：区域装置进阶"),
    ("base:research_augment", "需要先完成研究：改装"),
    ("base:research_craft_auto", "需要先完成研究：自动合成"),
    ("base:research_distill", "需要先完成研究：蒸馏"),
    ("base:research_essence_basic", "需要先完成研究：谐质基础"),
    (
        "base:research_essence_transport",
        "需要先完成研究：谐质传输",
    ),
    ("base:research_field_basic", "需要先完成研究：场域基础"),
    ("base:research_field_tune", "需要先完成研究：场域调谐"),
    ("base:research_harmony_wood", "需要先完成研究：谐木"),
    ("base:research_infusion_basic", "需要先完成研究：注谐基础"),
    ("base:research_lattice", "需要先完成研究：晶格"),
    ("base:research_merge_equip", "需要先完成研究：装备合并"),
    ("base:research_node_craft", "需要先完成研究：节点工艺"),
    ("base:research_remote_ops", "需要先完成研究：远程操作"),
    ("base:research_ritual_basic", "需要先完成研究：仪式基础"),
    ("base:research_sigil", "需要先完成研究：刻印"),
    ("base:research_small_gen", "需要先完成研究：小型发电"),
    ("base:research_tool_adv", "需要先完成研究：工具进阶"),
    ("base:research_weaving", "需要先完成研究：织造"),
];

/// 研究项的提示语。
pub(crate) fn message(research: &str) -> &'static str {
    MESSAGES
        .iter()
        .find(|(r, _)| *r == research)
        .map_or("需要先完成研究", |(_, m)| m)
}

impl PlaceGate for TeamResearch {
    fn blocked(&self, _player: u64, item: &str) -> Option<&'static str> {
        // 研究全队共享，与是哪名玩家无关。物品名可能不带命名空间。
        let full = if item.contains(':') {
            None
        } else {
            Some(format!("base:{item}"))
        };
        let item = full.as_deref().unwrap_or(item);
        required_research(item)
            .into_iter()
            .find(|r| !self.is_unlocked(r))
            .map(message)
    }
}
