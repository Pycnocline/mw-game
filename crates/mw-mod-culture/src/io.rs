//! 培养站点每种物料独立计量；预留空间不允许被手动输入占用。
use super::{supply::PIPED, Rules};
use mw_culture::{LabIo, VatIo};
use mw_genome::Space;
use std::collections::BTreeMap;
#[derive(Clone)]
pub(super) struct Inventory {
    pub vat_w: u32,
    pub lab_w: u32,
    pub nutrient: bool,
    pub stock: BTreeMap<String, u32>,
}
impl Inventory {
    pub fn new() -> Self {
        Self {
            vat_w: 32,
            lab_w: 200,
            nutrient: true,
            stock: BTreeMap::new(),
        }
    }
    pub fn transfer(&mut self, key: &str, n: u32, add: bool, r: &Rules) -> Result<(), String> {
        if n == 0 {
            return Err("数量应为正".into());
        }
        if add {
            if !r.input(key) || self.stock.get(key).map_or(0, |&v| v).saturating_add(n) > 1_000_000
            {
                return Err("未知耗材或超出输入仓容量".into());
            }
            self.credit(key.into(), n);
        } else if !self.debit(key, n) {
            return Err("库存不足".into());
        }
        Ok(())
    }
    pub fn credit(&mut self, key: String, n: u32) {
        *self.stock.entry(key).or_default() += n;
    }
    fn debit(&mut self, key: &str, n: u32) -> bool {
        let Some(left) = self.have(key).checked_sub(n) else {
            return false;
        };
        if left == 0 {
            self.stock.remove(key);
        } else {
            self.stock.insert(key.into(), left);
        }
        true
    }
}
impl Space for Inventory {
    fn short_by(&self, need: &[(&str, u32)]) -> Vec<(String, u32)> {
        need.iter()
            .filter_map(|(k, n)| {
                let miss = self.have(k).saturating_add(*n).saturating_sub(2_000_000);
                (miss > 0).then(|| (k.to_string(), miss))
            })
            .collect()
    }
}
impl VatIo for Inventory {
    fn power_w(&self) -> u32 {
        self.vat_w
    }
    fn region_temp(&self) -> u8 {
        3
    }
    fn nutrient_supplied(&self) -> bool {
        self.nutrient
    }
    fn space(&self) -> &dyn Space {
        self
    }
    fn have(&self, k: &str) -> u32 {
        if k == PIPED {
            return 1_000_000;
        }
        self.stock.get(k).copied().unwrap_or(0)
    }
    fn take(&mut self, k: &str, n: u32) -> bool {
        k == PIPED || self.debit(k, n)
    }
}
impl LabIo for Inventory {
    fn power_w(&self) -> u32 {
        self.lab_w
    }
    fn space(&self) -> &dyn Space {
        self
    }
    fn take(&mut self, k: &str, n: u32) -> bool {
        self.debit(k, n)
    }
    fn available(&self, k: &str) -> Option<u32> {
        Some(self.have(k))
    }
}
