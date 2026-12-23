//! 参考实现：逐批记账、逐个开工，不做任何合批。

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use mw_machine::{FluidId, Recipe};
use mw_plant_line::{Conditions, GroupId, Ledger, Line, Res, Stock, TICK_MS};

type Key = [mw_coord::Coord; 3];
/// (组, 开工刻, 进度, 产出)
pub type Item = (GroupId, u64, u64, Vec<(Res, u64)>);

struct Batch {
    group: GroupId,
    started: u64,
    progress: u64,
    outputs: Vec<(Res, u64)>,
}

pub struct Slow {
    pub ledger: Ledger,
    devices: BTreeMap<Key, GroupId>,
    recipes: BTreeMap<GroupId, Recipe>,
    running: Vec<Batch>,
    rates: (u64, u64),
    credit: (u64, u64),
    buffer: u64,
    tick: u64,
}

pub fn batches(line: &Line) -> Vec<Item> {
    let mut out = Vec::new();
    for (id, group) in line.groups() {
        for c in group.cohorts() {
            for _ in 0..c.count {
                out.push((id.clone(), c.started, c.progress_ms, c.outputs.clone()));
            }
        }
    }
    out.sort();
    out
}

fn get(stock: &Stock, res: Res) -> u64 {
    stock.get(&res).copied().unwrap_or(0)
}

fn change(stock: &mut Stock, res: Res, delta: i64) {
    let value = get(stock, res) as i64 + delta;
    assert!(value >= 0);
    if value == 0 {
        stock.remove(&res);
    } else {
        stock.insert(res, value as u64);
    }
}

/// 流体一毫升只占百分之一件。
fn piece(res: Res) -> (u64, u64) {
    match res {
        Res::Item(_) => (1000, 1),
        Res::Fluid(_) => (10, 100),
    }
}

/// 一件（一毫升）一件地过出入口。
fn pipe(from: &mut Stock, to: &mut Stock, held: &BTreeSet<Res>, credit: &mut u64, rate: u64) {
    let stuck = |from: &Stock| from.keys().all(|r| held.contains(r));
    if stuck(from) {
        *credit = 0;
        return;
    }
    *credit += rate * TICK_MS;
    while let Some(&res) = from.keys().find(|r| !held.contains(r)) {
        let cost = piece(res).0;
        if *credit < cost {
            break;
        }
        change(from, res, -1);
        change(to, res, 1);
        *credit -= cost;
    }
    if stuck(from) {
        *credit = 0;
    }
}

fn goods(items: &[(u32, u32)], fluids: &[(FluidId, u32)]) -> Vec<(Res, u64)> {
    let mut out = Vec::new();
    for &(i, n) in items {
        out.push((Res::Item(i), u64::from(n)));
    }
    for &(f, n) in fluids {
        out.push((Res::Fluid(f), u64::from(n)));
    }
    out
}

impl Slow {
    pub fn new(intake: u64, output: u64, buffer: u64) -> Self {
        Self {
            ledger: Ledger::default(),
            devices: BTreeMap::new(),
            recipes: BTreeMap::new(),
            running: Vec::new(),
            rates: (intake, output),
            credit: (0, 0),
            buffer,
            tick: 0,
        }
    }

    pub fn offer(&mut self, res: Res, n: u64) {
        change(&mut self.ledger.inbound, res, n as i64);
    }

    pub fn add_device(&mut self, at: Key, id: GroupId, recipe: &Recipe) {
        self.remove_device(at);
        self.recipes.insert(id.clone(), recipe.clone());
        self.devices.insert(at, id);
    }

    fn count(&self, id: &GroupId) -> usize {
        self.devices.values().filter(|g| *g == id).count()
    }

    fn busy(&self, id: &GroupId) -> usize {
        self.running.iter().filter(|b| &b.group == id).count()
    }

    fn wanted(&self, res: Res) -> bool {
        let mut ids = self.devices.values();
        ids.any(|id| self.inputs(id).iter().any(|&(r, _)| r == res))
    }

    fn inputs(&self, id: &GroupId) -> Vec<(Res, u64)> {
        goods(&self.recipes[id].inputs, &self.recipes[id].fluids.inputs)
    }

    pub fn remove_device(&mut self, at: Key) -> bool {
        let Some(id) = self.devices.remove(&at) else {
            return false;
        };
        while self.busy(&id) > self.count(&id) {
            let youngest = self
                .running
                .iter()
                .enumerate()
                .filter(|(_, b)| b.group == id)
                .min_by_key(|(_, b)| (b.progress, Reverse(b.started)))
                .map(|(i, _)| i)
                .unwrap();
            let gone = self.running.remove(youngest);
            for (res, k) in self.inputs(&id) {
                change(&mut self.ledger.stock, res, k as i64);
            }
            for (res, k) in gone.outputs {
                change(&mut self.ledger.reserved, res, -(k as i64));
            }
        }
        // 最后一台用这种料的设备拆了，库存里的退出去。
        for (res, _) in self.inputs(&id) {
            let left = get(&self.ledger.stock, res);
            if !self.wanted(res) && left > 0 {
                change(&mut self.ledger.stock, res, -(left as i64));
                change(&mut self.ledger.ready, res, left as i64);
            }
        }
        true
    }

    fn try_start(&mut self, id: &GroupId, outputs: &[(Res, u64)]) -> bool {
        let inputs = self.inputs(id);
        let l = &self.ledger;
        let fits = self.busy(id) < self.count(id)
            && inputs.iter().all(|&(r, k)| get(&l.stock, r) >= k)
            && outputs.iter().all(|&(r, k)| {
                get(&l.ready, r) + get(&l.reserved, r) + k <= self.buffer * piece(r).1
            });
        if !fits {
            return false;
        }
        for (res, k) in inputs {
            change(&mut self.ledger.stock, res, -(k as i64));
        }
        for &(res, k) in outputs {
            change(&mut self.ledger.reserved, res, k as i64);
        }
        self.running.push(Batch {
            group: id.clone(),
            started: self.tick,
            progress: 0,
            outputs: outputs.to_vec(),
        });
        true
    }

    fn start(&mut self, conditions: &Conditions) {
        let mut order = BTreeSet::new();
        for (id, outputs) in &conditions.open {
            let Some(first) = self.devices.iter().find(|(_, g)| *g == id) else {
                continue;
            };
            let mut outputs = outputs.clone();
            if outputs.is_empty() {
                let recipe = &self.recipes[id];
                outputs = goods(&recipe.outputs, &recipe.fluids.outputs);
            }
            let full =
                |r: Res| self.wanted(r) && get(&self.ledger.stock, r) >= self.buffer * piece(r).1;
            if outputs.iter().any(|&(r, _)| full(r)) {
                continue;
            }
            order.insert((*first.0, id.clone(), outputs));
        }
        loop {
            let mut any = false;
            for (_, id, outputs) in &order {
                any |= self.try_start(id, outputs);
            }
            if !any {
                break;
            }
        }
    }

    pub fn step(&mut self, conditions: &Conditions) {
        let l = &mut self.ledger;
        pipe(
            &mut l.inbound,
            &mut l.stock,
            &BTreeSet::new(),
            &mut self.credit.0,
            self.rates.0,
        );
        self.start(conditions);
        let mut power = conditions.power;
        self.running.sort_by(|a, b| {
            let left = (a.started, &a.group, Reverse(a.progress));
            left.cmp(&(b.started, &b.group, Reverse(b.progress)))
        });
        let mut kept = Vec::new();
        for mut batch in std::mem::take(&mut self.running) {
            let mode = self.recipes[&batch.group].modes[0];
            if mode.power <= power {
                power -= mode.power;
                batch.progress += TICK_MS;
            }
            if batch.progress < mode.duration_ms {
                kept.push(batch);
                continue;
            }
            for &(res, k) in &batch.outputs {
                change(&mut self.ledger.reserved, res, -(k as i64));
                let inside = self.wanted(res);
                let l = &mut self.ledger;
                let to = if inside { &mut l.stock } else { &mut l.ready };
                change(to, res, k as i64);
            }
        }
        self.running = kept;
        let l = &mut self.ledger;
        pipe(
            &mut l.ready,
            &mut l.delivered,
            &conditions.held,
            &mut self.credit.1,
            self.rates.1,
        );
        self.tick += 1;
    }

    pub fn batches(&self) -> Vec<Item> {
        let mut out: Vec<Item> = self
            .running
            .iter()
            .map(|b| (b.group.clone(), b.started, b.progress, b.outputs.clone()))
            .collect();
        out.sort();
        out
    }
}
