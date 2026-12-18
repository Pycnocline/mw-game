//! 浇铸记账：熔池按微份计量，浇铸时整份扣除，不足一个部件就不开浇。

use std::collections::BTreeMap;

use crate::tool::Part;

/// 1 份材料等于多少微份。
pub const UNITS_PER_PART_UNIT: u32 = 120;

/// 熔池：每种液态材料单独计量。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Pool {
    micro: BTreeMap<String, u32>,
}

impl Pool {
    pub fn new() -> Self {
        Self::default()
    }

    /// 熔入若干份材料（锭或粉折算后的份数）。
    pub fn melt(&mut self, material: &str, parts: u32) {
        self.add_micro(material, parts * UNITS_PER_PART_UNIT);
    }

    pub fn add_micro(&mut self, material: &str, micro: u32) {
        *self.micro.entry(material.to_string()).or_insert(0) += micro;
    }

    pub fn micro(&self, material: &str) -> u32 {
        self.micro.get(material).copied().unwrap_or(0)
    }

    /// 能否浇一个该部件。
    pub fn can_cast(&self, material: &str, part: Part) -> bool {
        self.micro(material) >= part.cost_micro()
    }

    /// 浇一个部件，成功时扣除并返回 true；不足则不动。
    pub fn cast(&mut self, material: &str, part: Part) -> bool {
        let cost = part.cost_micro();
        match self.micro.get_mut(material) {
            Some(have) if *have >= cost => {
                *have -= cost;
                if *have == 0 {
                    self.micro.remove(material);
                }
                true
            }
            _ => false,
        }
    }
}
