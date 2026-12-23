//! 终局巨构的无图形规则核心：天体解析炉等终局设备的批次、进度、余量与缺口原因。
//!
//! 全部是整数计量，不使用随机数和系统时钟，时间由调用方以毫秒推进。本包不依赖任何
//! 其他项目模块：库存、供电、结构成形都由调用方（机器层）以本包的公开类型传入，
//! 本包只回答“能不能开工、缺什么、这一刻产出什么”。规则依据 `docs/design/endgame/`。
#![allow(missing_docs)] // 待补文档，补完改为 warn，见 Issue 556

pub mod archive;
pub mod catalyst;
pub mod catalyst_focus;
pub mod catalyst_milestones;
pub mod endgame_cls_component_1;
pub mod endgame_cls_component_2;
pub mod endgame_cls_component_later;
pub mod endgame_cls_dense_core;
pub mod endgame_cls_preset_later;
pub mod endgame_cls_quest_later;
pub mod endgame_cls_reward;
pub mod endgame_cls_reward_later;
pub mod endgame_cls_structure_1;
pub mod endgame_cls_structure_2;
pub mod endgame_cls_structure_later;
pub mod endgame_cls_upgrade;
pub mod resolver;
pub mod star_core;
pub mod star_forge;
pub mod star_upgrades;
pub mod vault_tower;

/// 物品或流体的编号，含义由调用方定义，本包只当作不透明的键。
pub type Key = u32;
