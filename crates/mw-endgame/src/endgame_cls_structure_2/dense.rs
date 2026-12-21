//! 致密压缩与微粒收集阵列的结构件：图鉴终端、解封器、收集阵列成形。

use crate::archive::{Atlas, Material};
use crate::Key;
use std::collections::BTreeSet;

/// 解封返还比例，百分之几（提议 B：目标数量的 50%）。
pub const UNSEAL_PERCENT: u64 = 50;

/// 一颗致密核解封后返还的材料份数：`target × 50%`，向下取整。图鉴点亮不受影响。
pub fn unseal_refund(material: &Material) -> u64 {
    material.target * UNSEAL_PERCENT / 100
}

/// 图鉴终端的一行：一族的点亮情况与未点亮时仍需的材料。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FamilyRow {
    /// 族号。
    pub family: u16,
    /// 该族是否已有致密核。
    pub lit: bool,
    /// 未点亮时该族各材料与目标数量；已点亮为空。
    pub need: Vec<(Key, u64)>,
}

/// 按族列出图鉴，族号升序。
pub fn terminal(atlas: &Atlas, materials: &[Material]) -> Vec<FamilyRow> {
    let families: BTreeSet<u16> = materials.iter().map(|m| m.family).collect();
    families
        .into_iter()
        .map(|family| {
            let lit = atlas.lit(family);
            let need = if lit {
                Vec::new()
            } else {
                materials
                    .iter()
                    .filter(|m| m.family == family)
                    .map(|m| (m.key, m.target))
                    .collect()
            };
            FamilyRow { family, lit, need }
        })
        .collect()
}

/// 收集阵列成形失败的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArrayError {
    /// 没有控制器，或控制器不止一个。
    Controller,
    /// 没有收集单元。
    NoCells,
}

/// 由方块标识检查收集阵列，成功返回并行数（收集单元数）。
pub fn assemble_array(blocks: &[&str]) -> Result<u32, ArrayError> {
    let count = |id: &str| blocks.iter().filter(|b| **b == id).count() as u32;
    if count("base:particle_array_controller") != 1 {
        return Err(ArrayError::Controller);
    }
    match count("base:particle_array_cell") {
        0 => Err(ArrayError::NoCells),
        n => Ok(n),
    }
}
