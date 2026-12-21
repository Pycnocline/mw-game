//! 终局结构件（二）：恒星熔炉的控制台、催化熔炉与再生设备、储能塔部件、致密压缩与微粒收集阵列。
//!
//! 按结构拆成四个子模块；规则本体仍在 [`crate::star_core`]、[`crate::catalyst`]、
//! [`crate::vault_tower`]、[`crate::archive`]，这里只补“方块如何读数、如何成形、如何拒绝”。
//! 整数、无时钟。

pub mod catalyst;
pub mod dense;
pub mod forge;
pub mod vault;
