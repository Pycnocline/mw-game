use crate::Cond;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Observation {
    Stock { item: String, amount: u64 },
    Power { lost: bool },
    StoreFull { item: String, full: bool },
    OrderLate { order: u64, late: bool },
    Starved { machine: u64, starved: bool },
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Snapshot {
    stock: BTreeMap<String, u64>,
    lost: bool,
    full: BTreeSet<String>,
    late: BTreeSet<u64>,
    starved: BTreeSet<u64>,
}

fn set<T: Ord>(items: &mut BTreeSet<T>, item: T, active: bool) {
    if active {
        items.insert(item);
    } else {
        items.remove(&item);
    }
}

impl Snapshot {
    pub fn apply(&mut self, obs: Observation) {
        match obs {
            Observation::Stock { item, amount } => {
                self.stock.insert(item, amount);
            }
            Observation::Power { lost } => self.lost = lost,
            Observation::StoreFull { item, full } => set(&mut self.full, item, full),
            Observation::OrderLate { order, late } => set(&mut self.late, order, late),
            Observation::Starved { machine, starved } => set(&mut self.starved, machine, starved),
        }
    }

    pub fn holds(&self, cond: &Cond) -> bool {
        match cond {
            Cond::StockBelow { item, n } => self.stock.get(item).is_some_and(|amount| amount < n),
            Cond::StockAbove { item, n } => self.stock.get(item).is_some_and(|amount| amount > n),
            Cond::PowerLost => self.lost,
            Cond::StoreFull { item } => self.full.contains(item),
            Cond::OrderLate { order } => self.late.contains(order),
            Cond::Starved { machine } => self.starved.contains(machine),
        }
    }
}
