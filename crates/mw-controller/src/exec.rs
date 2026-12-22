//! 执行一个触发器：条件、搬运和暂存的归还。

use crate::{Controller, Store, MOVE_KINDS};
use mw_logistics::store::ItemStore;
use mw_logistics::{ItemId, Stack};
use mw_program::{Move, Stmt, Test};
use mw_world::BlockPos;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, RwLockReadGuard, RwLockWriteGuard};

fn read(store: &Store) -> RwLockReadGuard<'_, dyn ItemStore + 'static> {
    store.read().unwrap_or_else(|e| e.into_inner())
}

fn write(store: &Store) -> RwLockWriteGuard<'_, dyn ItemStore + 'static> {
    store.write().unwrap_or_else(|e| e.into_inner())
}

struct Run<'a> {
    sets: &'a BTreeMap<String, BTreeSet<u32>>,
    labels: &'a BTreeMap<BlockPos, String>,
    resolve: &'a mut dyn FnMut(BlockPos) -> Option<Store>,
    budget: &'a mut u32,
    held: &'a mut Vec<Stack>,
}

impl Run<'_> {
    fn spend(&mut self) {
        *self.budget = self.budget.saturating_sub(1);
    }

    /// 这些名字指向的容器，按名字出现顺序、同名按坐标；同一个容器只算一次。
    fn stores(&mut self, names: &[String]) -> Vec<Store> {
        let mut out: Vec<Store> = Vec::new();
        for name in names {
            for (&pos, label) in self.labels {
                if label != name {
                    continue;
                }
                if let Some(store) = (self.resolve)(pos) {
                    if !out.iter().any(|s| Arc::ptr_eq(s, &store)) {
                        out.push(store);
                    }
                }
            }
        }
        out
    }

    /// 这些容器里规则放行的物品总件数。
    fn count(&mut self, stores: &[Store], set: &BTreeSet<u32>) -> u64 {
        let mut total = 0;
        for store in stores {
            let mut seen: BTreeSet<ItemId> = BTreeSet::new();
            loop {
                self.spend();
                let guard = read(store);
                let next = guard.peek(&|i| set.contains(&i) && !seen.contains(&i));
                let Some(stack) = next else { break };
                total += u64::from(guard.takeable(stack.item).unwrap_or(0));
                seen.insert(stack.item);
            }
        }
        total
    }

    /// `item` 最多还能往目标放几件；目标说不出存量时按放不了处理。
    fn room(upto: u32, to: &[Store], item: ItemId) -> u32 {
        let mut have = 0u32;
        for store in to {
            let Some(n) = read(store).held(item) else {
                return 0;
            };
            have = have.saturating_add(n);
        }
        upto.saturating_sub(have)
    }

    /// 依次放进目标，返回放不下的件数。
    fn give(to: &[Store], item: ItemId, mut count: u32) -> u32 {
        for store in to {
            if count == 0 {
                break;
            }
            count -= write(store).give(Stack { item, count }).min(count);
        }
        count
    }

    fn moving(&mut self, m: &Move) {
        let sets = self.sets;
        let set = m.filter.as_ref().and_then(|r| sets.get(&r.encode()));
        let (from, to) = (self.stores(&m.from), self.stores(&m.to));
        if to.is_empty() {
            return;
        }
        let mut left = m.batch.unwrap_or(u32::MAX);
        let mut kinds = 0;
        for source in &from {
            // 来源同时也是目标时不对它自己搬。
            let targets: Vec<Store> = to
                .iter()
                .filter(|t| !Arc::ptr_eq(t, source))
                .cloned()
                .collect();
            let mut tried: BTreeSet<ItemId> = BTreeSet::new();
            while left > 0 && kinds < MOVE_KINDS && !targets.is_empty() {
                let allowed = |i: ItemId| set.is_none_or(|s| s.contains(&i)) && !tried.contains(&i);
                self.spend();
                let seen = read(source).peek(&allowed);
                // 说不出内容的容器直接按取出的结果决定。
                let (item, mut want) = match seen {
                    Some(stack) => (Some(stack.item), left),
                    None if m.keep.is_none() && m.upto.is_none() => (None, left),
                    None => break,
                };
                if let Some(item) = item {
                    tried.insert(item);
                    if let Some(keep) = m.keep {
                        let have = read(source).takeable(item).unwrap_or(0);
                        want = want.min(have.saturating_sub(keep));
                    }
                    if let Some(upto) = m.upto {
                        want = want.min(Self::room(upto, &targets, item));
                    }
                    if want == 0 {
                        continue;
                    }
                }
                let taken = write(source).take(want, &|i| {
                    item.map_or(
                        set.is_none_or(|s| s.contains(&i)) && !tried.contains(&i),
                        |x| i == x,
                    )
                });
                let Some(stack) = taken else {
                    match item {
                        Some(_) => continue,
                        None => break,
                    }
                };
                kinds += 1;
                tried.insert(stack.item);
                let rest = Self::give(&targets, stack.item, stack.count);
                left -= stack.count - rest;
                if rest > 0 {
                    self.put_back(source, stack.item, rest);
                }
            }
        }
    }

    /// 目标收不下的放回来源；来源也不收（机器出料面）就暂存。
    fn put_back(&mut self, source: &Store, item: ItemId, count: u32) {
        let rest = Self::give(std::slice::from_ref(source), item, count);
        if rest == 0 {
            return;
        }
        match self.held.iter_mut().find(|s| s.item == item) {
            Some(s) => s.count += rest,
            None => self.held.push(Stack { item, count: rest }),
        }
    }

    /// 暂存里的物品先试着放进这条语句的目标。
    fn flush(&mut self, m: &Move) {
        if self.held.is_empty() {
            return;
        }
        let sets = self.sets;
        let set = m.filter.as_ref().and_then(|r| sets.get(&r.encode()));
        let to = self.stores(&m.to);
        for stack in self.held.iter_mut() {
            if set.is_none_or(|s| s.contains(&stack.item)) {
                *self.budget = self.budget.saturating_sub(1);
                stack.count = Self::give(&to, stack.item, stack.count);
            }
        }
        self.held.retain(|s| s.count > 0);
    }

    fn body(&mut self, stmts: &[Stmt]) {
        for stmt in stmts {
            match stmt {
                Stmt::Move(m) => {
                    self.flush(m);
                    // 暂存没清空时不再取新货，免得越积越多。
                    if self.held.is_empty() {
                        self.moving(m);
                    }
                }
                Stmt::If(i) => {
                    let stores = self.stores(&i.labels);
                    let sets = self.sets;
                    let have = sets
                        .get(&i.filter.encode())
                        .map_or(0, |set| self.count(&stores, set));
                    let yes = match i.test {
                        Test::Less => have < u64::from(i.n),
                        Test::AtLeast => have >= u64::from(i.n),
                    };
                    self.body(if yes { &i.then } else { &i.other });
                }
            }
        }
    }
}

pub(crate) fn run(
    controller: &mut Controller,
    index: usize,
    resolve: &mut dyn FnMut(BlockPos) -> Option<Store>,
    budget: &mut u32,
) {
    let Controller {
        program,
        sets,
        labels,
        held,
        ..
    } = controller;
    let mut run = Run {
        sets,
        labels,
        resolve,
        budget,
        held,
    };
    run.body(&program.triggers[index].body);
}
