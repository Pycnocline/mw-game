use crate::common::Site;
use mw_culture::{Ctx, Lab, LabIo, LabRules};
use mw_genome::{Dec, Enc, GeneBank, MutationTable, Schema, Space};
use std::collections::BTreeMap;
pub fn rules() -> LabRules {
    LabRules::from_json(include_str!("../fixtures/jobs.json")).unwrap()
}
pub fn ctx<'a>(schema: &'a Schema, bank: &'a GeneBank, t: &'a MutationTable) -> Ctx<'a> {
    Ctx {
        schema,
        bank,
        table: Some(t),
        site: &Site,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Io {
    pub stock: BTreeMap<String, u32>,
    pub power: u32,
    pub spent_free: u32,
}
impl Io {
    pub fn new(item: &str, n: u32) -> Self {
        Self {
            stock: [(item.into(), n)].into(),
            power: 200,
            spent_free: 30,
        }
    }
}
impl Space for Io {
    fn short_by(&self, need: &[(&str, u32)]) -> Vec<(String, u32)> {
        need.iter()
            .filter(|&&(id, n)| id == "fluid_spent_medium" && n > self.spent_free)
            .map(|&(id, n)| (id.to_owned(), n - self.spent_free))
            .collect()
    }
}
impl LabIo for Io {
    fn power_w(&self) -> u32 {
        self.power
    }
    fn space(&self) -> &dyn Space {
        self
    }
    fn available(&self, item: &str) -> Option<u32> {
        Some(self.stock.get(item).copied().unwrap_or(0))
    }
    fn take(&mut self, item: &str, n: u32) -> bool {
        let have = self.stock.entry(item.to_owned()).or_default();
        if *have < n {
            return false;
        }
        *have -= n;
        true
    }
}
pub fn reload(lab: &Lab) -> Lab {
    let mut e = Enc::new();
    lab.encode(&mut e);
    let bytes = e.finish();
    let mut d = Dec::new(&bytes);
    let next = Lab::decode(&mut d).unwrap();
    d.finish().unwrap();
    next.encode(&mut e);
    assert_eq!(e.finish(), bytes);
    next
}
